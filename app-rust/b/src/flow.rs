use super::*;
#[wasm_bindgen]
extern "C" {
    type Label;
    #[wasm_bindgen(method, structural, js_name = localeCompare)]
    fn compare(this: &Label, other: &str) -> i32;
    type Animated;
    #[wasm_bindgen(method, structural, catch, js_name = getAnimations)]
    fn animations(this: &Animated) -> Res<Array>;
}

#[derive(Clone, Copy, PartialEq)]
enum Hit{Node(usize),Edge(usize)}

#[derive(Default, Clone)]
struct Fade{from:f64,to:f64,now:Option<f64>}

impl Fade {
    fn at(&mut self, target: f64, part: f64) -> f64 {
        if self.to!=target {
            self.from = self.now.unwrap_or(target);
            self.to = target
        }
        let a = self.from+(target-self.from)*part;
        self.now = Some(a);
        a
    }
}
pub(super) struct Flow {
    pub el: Canvas, ctx: Context, frame: HtmlElement, tip: HtmlElement, words: Vec<String>,
    current: Rows, pending: Option<Rows>, graph: Graph, paths: Vec<Path2d>, selected: Option<Hit>,
    since: f64, nodes: Vec<Fade>, edges: Vec<Fade>, raf: i32, fade: i32, refresh_cb: Function, draw_cb: Function
}

impl Drop for Flow {
    fn drop(&mut self) {
        let _ = window().cancel_animation_frame(self.raf);
        let _ = window().cancel_animation_frame(self.fade);
    }
}

impl Flow {
    pub fn new(el: Canvas, labels: &str) -> Res<Self> {
        let frame: HtmlElement = el.parent_element().ok_or(JsValue::NULL)?.unchecked_into();
        let tip = frame.last_element_child().ok_or(JsValue::NULL)?.unchecked_into();
        Ok(Self {
            ctx: context(&el)?, el, frame, tip, words: labels.split('|').map(str::to_owned).collect(),
            current: vec![], pending: None, graph: Graph::default(), paths: vec![], selected: None, since: 0., nodes: vec![], edges: vec![], raf: 0, fade: 0,
            refresh_cb: callback(||update(|v|if let Some(g) = &mut v.flow{g.refresh()}else{Ok(())})),
            draw_cb: callback(||update(View::draw_flow))
        })
    }
    pub fn set(&mut self, rows: Rows) {
        self.pending = Some(rows);
        if self.selected.is_none(){frame(&mut self.raf,&self.refresh_cb)}
    }
    pub fn resize(&mut self) -> Res {
        self.selected = None;
        self.tip.set_hidden(true);
        self.refresh()
    }
    pub fn resume(&mut self) -> Res {
        if self.pending.is_some() && self.selected.is_none(){self.refresh()}else{self.draw()}
    }
    fn refresh(&mut self) -> Res {
        if !self.el.is_connected()||doc().hidden()||self.el.client_width()==0||self.el.client_height()==0{return Ok(())}
        if self.selected.is_none() && let Some(rows) = self.pending.take(){self.current=rows}
        let (w, h) = size(&self.el, &self.ctx, true)?;
        self.frame.toggle_attribute_with_force("data-empty", self.current.is_empty())?;
        let first = self.graph.nodes.is_empty();
        self.graph = layout(&self.current, w, h, |a, b| {
            js_sys::JsString::from(a).unchecked_ref::<Label>().compare(b).cmp(&0)
        });
        self.paths.clear();
        self.nodes = vec![Fade::default(); self.graph.nodes.len()];
        self.edges = vec![Fade::default(); self.graph.edges.len()];
        for e in &self.graph.edges {
            let x = self.graph.nodes[e.ends[0]].x+15.;
            let r = self.graph.nodes[e.ends[1]].x;
            let m = (x+r)/2.;
            let [y, z] = e.y;
            let t = e.thick;
            let path = Path2d::new()?;
            path.move_to(x, y);
            path.bezier_curve_to(m, y, m, z, r, z);
            path.line_to(r, z+t);
            path.bezier_curve_to(m, z+t, m, y+t, x, y+t);
            path.close_path();
            self.paths.push(path)
        }
        self.draw()?;
        if first && !self.graph.nodes.is_empty() && let Ok(list) = self.el.unchecked_ref::<Animated>().animations() {
            for a in list.iter() {
                let a = a.unchecked_into::<web_sys::Animation>();
                a.cancel();
                let _ = a.play();
            }
        }
        Ok(())
    }
    pub fn draw(&mut self) -> Res {
        let _ = window().cancel_animation_frame(self.fade);
        let g = &self.graph;
        if g.nodes.is_empty()||doc().hidden(){return Ok(())}
        let part = if reduced(){1.}else{((now()-self.since)/300.).min(1.)};
        if part<1.{frame(&mut self.fade,&self.draw_cb)}
        let (w, h) = (self.el.client_width() as f64, self.el.client_height() as f64);
        let font = if window().inner_width()?.as_f64().unwrap_or(1024.)<=768.{10.}else{12.};
        let limit = if self.frame.parent_element().is_some_and(|c|c.has_attribute("data-full")){45}else if font==10.{20}else{30};
        let mut nodes = vec![self.selected.is_none(); g.nodes.len()];
        let mut edges = vec![self.selected.is_none(); g.edges.len()];
        let mut light = [usize::MAX;2];
        if let Some(sel) = self.selected {
            light = match sel {
                Hit::Node(i) => [i, i], Hit::Edge(j) =>  {
                    edges[j] = true;
                    g.edges[j].ends
                }
            };
            for side in 0..2 {
                let mut stack = vec![light[side]];
                while let Some(i) = stack.pop() {
                    nodes[i] = true;
                    for &j in &g.nodes[i].links[side] {
                        if !edges[j] {
                            edges[j] = true;
                            stack.push(g.edges[j].ends[side])
                        }
                    }
                }
            }
        }
        let color = |i: usize| {
            let palette = if light.contains(&i){["#747ad8","#b8e9b0","#fff097","#ffb0b0"]}else{["#6a6fc5","#a8d4a0","#fddb8a","#f2a0a0"]};
            palette[g.nodes[i].layer]
        };
        let ctx = &self.ctx;
        ctx.clear_rect(0., 0., w, h);
        for (j, e) in g.edges.iter().enumerate() {
            let [a, b] = e.ends;
            let grad = ctx.create_linear_gradient(g.nodes[a].x+15., 0., g.nodes[b].x, 0.);
            grad.add_color_stop(0., color(a))?;
            grad.add_color_stop(1., color(b))?;
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.set_global_alpha(self.edges[j].at(if self.selected==Some(Hit::Edge(j)){0.5}else if !edges[j]{0.02}else{0.2}, part));
            ctx.fill_with_path_2d(&self.paths[j])
        }
        for &i in &g.order {
            let n = &g.nodes[i];
            ctx.set_global_alpha(self.nodes[i].at(if nodes[i]{1.}else{0.1}, part));
            ctx.set_fill_style_str(color(i));
            ctx.begin_path();
            ctx.rect(n.x, n.y, 15., n.h);
            ctx.fill()
        }
        ctx.set_font(&format!("{font}px {}", style(&self.el, "font-family")));
        ctx.set_text_baseline("middle");
        ctx.set_fill_style_str(if dark(){"#f5f5f7"}else{"#1d1d1f"});
        for (index, col) in g.cols.iter().enumerate() {
            let max = if index+1==g.cols.len(){w*0.2-7.}else{g.dx-24.};
            let mut sorted = col.clone();
            sorted.sort_by(|&a, &b|g.nodes[b].h.total_cmp(&g.nodes[a].h).then_with(||g.nodes[a].y.total_cmp(&g.nodes[b].y)));
            let mut ys = Vec::<f64>::new();
            for i in sorted {
                let n = &g.nodes[i];
                let y = n.mid();
                if ys.iter().any(|&v|(y-v).abs()<font){continue}ys.push(y);
                let chars: Vec<_>=n.name.chars().collect();
                let mut k = chars.len().min(limit);
                let part = |k|if n.layer<2{&chars[chars.len()-k..]}else{&chars[..k]};
                while k>0 && part(k).iter().map(|c|c.len_utf16()).sum::<usize>()>limit{k-=1}
                let mut text = n.name.clone();
                while k>0 && ((k<chars.len() && text==n.name)||ctx.measure_text(&text)?.width()>max) {
                    let s: String = part(k).iter().collect();
                    text = if n.layer<2{format!("...{s}")}else{format!("{s}...")};
                    k-=1
                }
                ctx.set_global_alpha(self.nodes[i].now.unwrap_or(1.));
                if ctx.measure_text(&text)?.width()<=max{ctx.fill_text(&text,n.x+20.,y)?}
            }
        }
        ctx.set_global_alpha(1.);
        Ok(())
    }
    pub fn pointer(&mut self, event: PointerEvent) -> Res {
        let (x, y) = (event.offset_x() as f64, event.offset_y() as f64);
        let d = window().device_pixel_ratio();
        let old = self.selected;
        self.selected = if matches!(event.type_().as_str(), "pointermove"|"pointerdown") {
            self.graph.order.iter().copied().find(|&i| {
                let n = &self.graph.nodes[i];
                x>=n.x && x<n.x+15. && y>=n.y && y<=n.y+n.h
            }).map(Hit::Node)
            .or_else(||self.paths.iter().rposition(|p|self.ctx.is_point_in_path_with_path_2d_and_f64(p, x*d, y*d)).map(Hit::Edge))
        } else{None};
        if self.selected!=old {
            self.since = now();
            self.resume()?
        }
        self.tip.set_hidden(self.selected.is_none());
        let Some(selected) = self.selected else{return Ok(())};
        let g = &self.graph;
        let text = match selected {
            Hit::Node(i) =>  {
                let n = &g.nodes[i];
                format!("{}\n{}: {}", n.name, self.words[4], self.words[n.layer])
            },
            Hit::Edge(i) =>  {
                let e = &g.edges[i];
                format!("{} → {}\n{}: {}", g.nodes[e.ends[0]].name, g.nodes[e.ends[1]].name, self.words[5], e.count)
            }
        };
        self.tip.set_text_content(Some(&text));
        for (prop, m, size, limit) in [("left", x, self.tip.offset_width(), self.el.client_width()), ("top", y, self.tip.offset_height(), self.el.client_height())] {
            let pos = if m+20.+size as f64>limit as f64{m-20.-size as f64}else{m+20.};
            self.tip.style().set_property(prop, &format!("{}px", pos.max(0.)))?
        }
        Ok(())
    }
}
