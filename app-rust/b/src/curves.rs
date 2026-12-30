use super::*;
use js_sys::{Date,Number};
fn units(mut n: f64, id: usize, axis: bool) -> String {
    if id==3{return n.to_string()}
    let mem = id==2;
    let base = if mem{1024.}else{1000.};
    let labels = if mem{&["B","KiB","MiB","GiB","TiB"][..]}else{&["B","kB","MB","GB","TB","PB","EB"][..]};
    let mut i = 0;
    while n>=base && i+1<labels.len() {
        i+=1;
        n/=base
    }
    let factor = if mem{1.}else{10.};
    let n = if axis{(n*factor).trunc()/factor}else if n>=100.{n.round()}else {
        Number::from(n).to_precision(3).ok().and_then(|s|String::from(s).parse().ok()).unwrap_or(n)
    };
    format!("{} {}{}", String::from(Number::from(n).to_locale_string("en-US")), labels[i], if mem{""}else{"/s"})
}

struct Line {
    stroke: Path2d, area: Path2d, fill: web_sys::CanvasGradient, color: String
}

struct Picture {
    series: Rc<Series>, left: f64, right: f64, top: f64, bottom: f64, w: f64, h: f64, end: f64, dx: f64, shift: f64,
    k: f64, from: f64, had: Vec<f64>, ticks: Vec<f64>, grid: Vec<f64>, labels: Vec<String>,
    lines: Vec<Line>, side: bool, fg: &'static str, start: f64, live: bool
}
pub(super) struct Plot {
    pub el: Canvas, ctx: Context, pub visible: bool, ids: Vec<usize>, picture: Option<Picture>,
    mouse: Option<(f64, f64)>, hint: HtmlElement, cross: HtmlElement,
    raf: i32, resize_id: i32, leave: i32, paint_cb: Function, resize_cb: Function, fade_cb: Function, remove_cb: Function
}

impl Drop for Plot {
    fn drop(&mut self) {
        let _ = window().cancel_animation_frame(self.raf);
        window().clear_timeout_with_handle(self.resize_id);
        window().clear_timeout_with_handle(self.leave);
        self.hint.remove();
        self.cross.remove()
    }
}

fn element(tag: &str, class: &str) -> Res<HtmlElement> {
    let e = doc().create_element(tag)?;
    e.set_class_name(class);
    Ok(e.unchecked_into())
}

fn action(el: &Canvas, f: impl Fn(&mut Plot, &Option<Rc<Series>>, bool) -> Res+'static) -> Function {
    let el = el.clone();
    callback(move||update(|v| {
        if let Some(p) = v.plots.iter_mut().find(|p|p.el==el){f(p,&v.series,v.live)?}Ok(())
    }))
}

impl Plot {
    pub fn new(el: Canvas, visible: bool) -> Res<Self> {
        let ids: Vec<usize> = el.get_attribute("data-series").unwrap_or_default().split(',').filter_map(|s|s.parse().ok()).filter(|&i|i<4).collect();
        if ids.is_empty(){return Err(JsValue::NULL)}
        Ok(Self {
            paint_cb: action(&el, |p, _, _|p.paint(now())),
            resize_cb: action(&el, |p, s, l|p.draw(s.clone(), false, l)),
            fade_cb: action(&el, |p, _, _| {
                p.hint.set_class_name("ov-hint gone");
                p.leave = window().set_timeout_with_callback_and_timeout_and_arguments_0(&p.remove_cb, 200)?;
                Ok(())
            }),
            remove_cb: action(&el, |p, _, _| {
                p.hint.remove();
                Ok(())
            }),
            ctx: context(&el)?, el, ids, visible, picture: None, mouse: None, hint: element("div", "ov-hint")?, cross: element("i", "ov-cross")?, raf: 0, resize_id: 0, leave: 0
        })
    }
    pub fn resize(&mut self) {
        window().clear_timeout_with_handle(self.resize_id);
        self.resize_id = window().set_timeout_with_callback_and_timeout_and_arguments_0(&self.resize_cb, 100).unwrap_or_default()
    }
    fn ready(&self) -> bool {
        self.visible && self.el.is_connected() && !doc().hidden() && self.el.closest("[data-paused]").ok().flatten().is_none()
    }
    pub fn draw(&mut self, series: Option<Rc<Series>>, animate: bool, live: bool) -> Res {
        let _ = window().cancel_animation_frame(self.raf);
        let Some(series) = series else{return Ok(())};
        if !self.ready()||self.el.offset_width()==0{return Ok(())}
        let ctx = &self.ctx;
        let (w, h) = size(&self.el, ctx, false)?;
        if w==0.||h==0.{return Ok(())}
        let side = self.el.closest("#ov-side")?.is_some();
        ctx.set_font(&format!("9px {}", style(&self.el, "font-family")));
        let dark = dark();
        let fg = if dark{"245,245,247"}else{"29,29,31"};
        let id = self.ids[0];
        let min = match id {
            3 if side => 100., 3 => 10., 2 => 104857600., _ => 60000.
        };
        let max = self.ids.iter().flat_map(|&i|series[i].iter()).map(|p|p.value as f64).fold(min, f64::max);
        let bottom = if side{h-8.}else{h};
        let (mut ticks, top) = ticks(max, side, bottom);
        let mut grid = vec![0.];
        grid.extend_from_slice(&ticks);
        if grid.last()!=Some(&max){grid.push(max)}
        let mut labels: Vec<_> = ticks.iter().map(|&t|units(t, id, true)).collect();
        let mut widest = 0f64;
        for label in &labels {
            widest = widest.max(ctx.measure_text(label)?.width())
        }
        let (left, right) = if side{((11.+widest).max(42.),w-10.)}else{(0.,w-(7.+widest).max(30.))};
        let k = (bottom-top)/max;
        let dx = (right-left)/58.;
        let end = series[id].back().ok_or(JsValue::NULL)?.ms as f64-1000.;
        let len = ticks.len();
        if len>1 && (ticks[len-1]-ticks[len-2])*k<9. {
            ticks.pop();
            labels.pop();
        }
        let (from, had) = if let Some(old) = self.picture.take().filter(|_|animate){(old.k,old.ticks)}else{(k,vec![])};
        let mut lines = vec![];
        for &i in &self.ids {
            let pts: Vec<_> = series[i].iter().map(|p|[right+(p.ms as f64-end)*dx/1000., bottom-k*p.value as f64]).collect();
            let stroke = Path2d::new()?;
            let mut last = pts[0];
            stroke.move_to(last[0], last[1]);
            for j in 1..pts.len() {
                let p = pts[j];
                let (pre, next, show) = handles(pts[j-1], p, pts.get(j+1).copied().unwrap_or(p));
                if show {
                    stroke.bezier_curve_to(last[0], last[1], pre[0], pre[1], p[0], p[1])
                }
                last = next
            }
            let area = Path2d::new_with_other(&stroke)?;
            area.line_to(pts.last().unwrap()[0], bottom);
            area.line_to(pts[0][0], bottom);
            area.close_path();
            let (color, low) = if i!=0{(format!("rgba({fg},.6)"),format!("rgba({fg},.3)"))}else if dark{("rgba(148,163,184,.78)".into(),"rgba(148,163,184,.32)".into())}else{("rgba(81,104,139,.75)".into(),"rgba(71,85,105,.28)".into())};
            let fill = ctx.create_linear_gradient(0., pts.iter().map(|p|p[1]).fold(bottom, f64::min), 0., bottom);
            fill.add_color_stop(0., &color)?;
            fill.add_color_stop(1., &low)?;
            lines.push(Line{stroke,area,fill,color})
        }
        let start = now();
        self.picture = Some(Picture {
            series, left, right, top, bottom, w, h, end, dx, shift: 0., k, from, had, ticks, grid, labels, lines, side, fg, start, live
        });
        self.paint(start)
    }
    fn paint(&mut self, time: f64) -> Res {
        if !self.ready(){return Ok(())}
        let Some(p) = &mut self.picture else{return Ok(())};
        let ctx = &self.ctx;
        let progress = if p.live && !reduced() {
            ((Date::now()-p.end-1250.)/1000.).max((time-p.start)/1000.).clamp(-0.25, 1.)
        } else{1.};
        let scale = (p.from+(p.k-p.from)*progress.max(0.))/p.k;
        let at = |t: f64|p.bottom-t*p.k*if p.had.contains(&t){scale}else{1.};
        p.shift = p.dx*(1.-progress);
        ctx.clear_rect(0., 0., p.w, p.h);
        ctx.set_fill_style_str(&format!("rgba({},.6)", p.fg));
        ctx.set_text_baseline("middle");
        ctx.set_text_align(if p.side{"right"}else{"left"});
        if p.side {
            ctx.set_stroke_style_str(&format!("rgba({},.1)", p.fg));
            ctx.set_line_width(1.);
            ctx.set_line_dash(&Array::of2(&4.into(), &2.into()))?;
            ctx.begin_path();
            for &t in &p.grid {
                let y = at(t).floor()+0.5;
                ctx.move_to(p.left, y);
                ctx.line_to(p.right, y)
            }
            ctx.stroke();
            ctx.set_line_dash(&Array::new())?;
        }
        for (&t, label) in p.ticks.iter().zip(&p.labels) {
            ctx.fill_text(label, if p.side{p.left-8.}else{p.right+4.}, at(t))?
        }
        ctx.save();
        ctx.begin_path();
        ctx.rect(p.left-1., p.top-0.75, (p.right-p.left).max(0.)+2.5, p.bottom-p.top+1.5);
        ctx.clip();
        // Transform the stroke path separately so the line width stays constant.
        let transform = web_sys::DomMatrix2dInit::new();
        transform.set_a(1.);
        transform.set_d(scale);
        transform.set_e(p.shift);
        transform.set_f(p.bottom*(1.-scale));
        for l in &p.lines {
            ctx.save();
            ctx.transform(1., 0., 0., scale, p.shift, p.bottom*(1.-scale))?;
            ctx.set_fill_style_canvas_gradient(&l.fill);
            ctx.set_global_alpha(0.7);
            ctx.fill_with_path_2d(&l.area);
            ctx.restore();
            let stroke = Path2d::new()?;
            stroke.unchecked_ref::<Stroke>().append(&l.stroke, &transform);
            ctx.set_stroke_style_str(&l.color);
            ctx.set_line_width(if p.side{1.}else{1.5});
            ctx.stroke_with_path(&stroke)
        }
        ctx.restore();
        if progress<1.{frame(&mut self.raf,&self.paint_cb)}
        self.hint()
    }
    pub fn pointer(&mut self, e: PointerEvent) -> Res {
        let Some(p) = &self.picture else{return Ok(())};
        let r = self.el.get_bounding_client_rect();
        let x = e.client_x() as f64-r.left();
        window().clear_timeout_with_handle(self.leave);
        if matches!(e.type_().as_str(), "pointerleave"|"pointercancel")||(e.type_()=="pointerup" && e.pointer_type()=="touch")||x<p.left||x>p.right {
            self.mouse = None;
            self.cross.remove();
            self.leave = window().set_timeout_with_callback_and_timeout_and_arguments_0(&self.fade_cb, 100)?;
            return Ok(())
        }
        self.hint.set_class_name("ov-hint");
        self.mouse = Some((x, e.client_y() as f64-r.top()));
        self.hint()
    }
    fn hint(&self) -> Res {
        let (Some(p), Some((mx, my))) = (&self.picture, self.mouse)else{return Ok(())};
        let parent = self.el.parent_element().ok_or(JsValue::NULL)?;
        let first = &p.series[self.ids[0]];
        let at = |i: usize|p.right+(first[i].ms as f64-p.end)*p.dx/1000.+p.shift;
        let n = (0..first.len()).min_by(|&a, &b|(at(a)-mx).abs().total_cmp(&(at(b)-mx).abs())).unwrap();
        self.cross.style().set_css_text(&format!("left:{}px;top:{}px;height:{}px", at(n).floor(), p.top, p.bottom-p.top));
        if !self.cross.is_connected() {
            parent.append_child(&self.cross)?;
        }
        if first[n].init {
            self.hint.remove();
            return Ok(())
        }
        let head = if let Some(card) = parent.closest(".ov-unit")?{card.query_selector(".ov-title")?}else {
            parent.parent_element().ok_or(JsValue::NULL)?.query_selector("header")?
        }.ok_or(JsValue::NULL)?;
        let names = head.query_selector_all("span")?;
        self.hint.set_text_content(None);
        for (j, &i) in self.ids.iter().enumerate() {
            let name = if self.ids.len()>1{names.get(j as u32)}else{head.first_child()}.and_then(|n|n.text_content()).unwrap_or_default();
            let point = p.series[i][n];
            let time = Date::new(&(point.ms as f64).into());
            let row = doc().create_element("div")?;
            let dot = doc().create_element("i")?;
            dot.set_attribute("data-series", &i.to_string())?;
            row.append_child(&dot)?;
            row.append_with_str_1(&format!("{name} ({:02}:{:02}:{:02}): {}", time.get_hours(), time.get_minutes(), time.get_seconds(), units(point.value as f64, i, false)))?;
            self.hint.append_child(&row)?;
        }
        let fresh = !self.hint.is_connected();
        let style = self.hint.style();
        if fresh {
            style.set_property("transition", "none")?;
            parent.append_child(&self.hint)?;
        }
        let w = self.hint.offset_width() as f64;
        let h = self.hint.offset_height() as f64;
        let pos = |m: f64, size: f64, limit: f64| {
            let x = if m+20.+size>limit{m-size-20.}else{m+20.};
            x.min(limit-size).max(0.)
        };
        let edge = parent.closest(".ov-card,#ov-side")?.ok_or(JsValue::NULL)?.get_bounding_client_rect().right()-self.el.get_bounding_client_rect().left()-4.;
        style.set_property("left", &format!("{}px", pos(mx, w, p.w).min(edge-w)))?;
        style.set_property("top", &format!("{}px", pos(my, h, p.h)))?;
        if fresh {
            let _ = self.hint.offset_width();
            style.remove_property("transition")?;
        }
        Ok(())
    }
}
#[wasm_bindgen]
extern "C" {
    type Stroke;
    #[wasm_bindgen(method, structural, js_name = addPath)]
    fn append(this: &Stroke, path: &Path2d, transform: &web_sys::DomMatrix2dInit);
}
