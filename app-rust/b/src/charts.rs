// Chart callbacks own snapshots only. In particular none of them can borrow
// the application, session or connection store during an input or paint event.
use crate::{metrics::Point,display_math::*};
use std::{cell::RefCell,collections::VecDeque,rc::Rc};
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d as Context,HtmlCanvasElement as Canvas,HtmlElement,Element,PointerEvent,Path2d,MutationObserver,MutationObserverInit,ResizeObserver,IntersectionObserver};
use js_sys::{Array,Function};
#[path = "curves.rs"] mod plots;
#[path = "flow.rs"] mod flow;
type Res<T = ()> = Result<T, JsValue>;
type Series = [VecDeque<Point>;4];
type Rows = Vec<[String;4]>;
fn window() -> web_sys::Window{web_sys::window().unwrap()}

fn doc() -> web_sys::Document{window().document().unwrap()}

fn now() -> f64 {
    window().performance().map_or_else(js_sys::Date::now, |p|p.now())
}

fn reduced() -> bool {
    window().match_media("(prefers-reduced-motion:reduce)").ok().flatten().is_some_and(|m|m.matches())
}

fn style(el: &Element, k: &str) -> String {
    window().get_computed_style(el).ok().flatten().and_then(|s|s.get_property_value(k).ok()).unwrap_or_default()
}

fn dark() -> bool {
    style(&doc().document_element().unwrap(), "color-scheme")=="dark"
}

fn context(el: &Canvas) -> Res<Context> {
    Ok(el.get_context("2d")?.ok_or(JsValue::NULL)?.dyn_into()?)
}

fn callback(f: impl FnMut()+'static) -> Function {
    Closure::<dyn FnMut()>::new(f).into_js_value().unchecked_into()
}

fn frame(id: &mut i32, f: &Function) {
    let _ = window().cancel_animation_frame(*id);
    *id = window().request_animation_frame(f).unwrap_or_default();
}

fn size(el: &Canvas, ctx: &Context, reset: bool) -> Res<(f64, f64)> {
    let (w, h, d) = (el.client_width() as f64, el.client_height() as f64, window().device_pixel_ratio());
    if reset||el.width()!=(w*d).round() as u32||el.height()!=(h*d).round() as u32 {
        el.set_width((w*d) as u32);
        el.set_height((h*d) as u32)
    }
    ctx.set_transform(d, 0., 0., d, 0., 0.)?;
    Ok((w, h))
}
thread_local!{static VIEW:RefCell<Option<View>>=const{RefCell::new(None)};}

fn update(f: impl FnOnce(&mut View) -> Res) {
    VIEW.with_borrow_mut(|slot| {
        if slot.is_none(){*slot=View::new().ok()}
        if let Some(v) = slot {
            let _ = f(v);
        }
    })
}

struct View {
    plots: Vec<plots::Plot>, flow: Option<flow::Flow>, series: Option<Rc<Series>>, live: bool,
    resize: Option<ResizeObserver>, intersection: Option<IntersectionObserver>, pointer: Function,
    _observers: Vec<MutationObserver>
}

fn watch(opts: MutationObserverInit, f: impl FnMut()+'static) -> Res<MutationObserver> {
    let obs = MutationObserver::new(&callback(f))?;
    obs.observe_with_options(&doc().document_element().unwrap(), &opts)?;
    Ok(obs)
}

impl View {
    fn new() -> Res<Self> {
        let pointer = Closure::<dyn FnMut(PointerEvent)>::new(|event: PointerEvent| {
            update(|v| {
                let Some(target) = event.current_target()else{return Ok(())};
                if let Some(p) = v.plots.iter_mut().find(|p|p.el.as_ref() as &JsValue==target.as_ref() as &JsValue){p.pointer(event)}
                else if let Some(g) = &mut v.flow && g.el.as_ref() as &JsValue == target.as_ref() as &JsValue {
                    g.pointer(event)
                } else { Ok(()) }
            })
        }).into_js_value().unchecked_into();
        let resize = Closure::<dyn FnMut(Array)>::new(|entries: Array|update(|v| {
            for e in entries.iter() {
                let el = e.unchecked_into::<web_sys::ResizeObserverEntry>().target();
                if let Some(p) = v.plots.iter_mut().find(|p|p.el.as_ref() as &Element==&el){p.resize()}
                else if let Some(g) = &mut v.flow && g.el.as_ref() as &Element==&el{g.resize()?}
            } Ok(())
        })).into_js_value();
        let intersection = Closure::<dyn FnMut(Array)>::new(|entries: Array|update(|v| {
            for e in entries.iter() {
                let e = e.unchecked_into::<web_sys::IntersectionObserverEntry>();
                if let Some(p) = v.plots.iter_mut().find(|p|p.el.as_ref() as &Element==&e.target()) {
                    p.visible = e.is_intersecting();
                    p.draw(v.series.clone(), false, v.live)?
                }
            } Ok(())
        })).into_js_value();
        let mut observers = vec![];
        for theme in [true, false] {
            let opts = MutationObserverInit::new();
            opts.set_attributes(true);
            opts.set_attribute_filter(&Array::of1(&if theme{"data-theme"}else{"style"}.into()));
            if let Ok(o) = watch(opts, move||update(|v| {
                if theme{v.redraw(false)?}v.draw_flow()
            })){observers.push(o)}
        }
        let opts = MutationObserverInit::new();
        opts.set_child_list(true);
        opts.set_subtree(true);
        if let Ok(o) = watch(opts, ||update(|v| {
            v.cleanup();
            Ok(())
        })){observers.push(o)}
        doc().add_event_listener_with_callback("visibilitychange", &callback(||update(|v| {
            v.redraw(false)?;
            if let Some(g) = &mut v.flow{g.resume()?}Ok(())
        })))?;
        let key = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
            if e.key()=="Escape" && let Ok(Some(el)) = doc().query_selector("#ov-flow[data-full] #ov-full") {
                el.unchecked_into::<HtmlElement>().click()
            }
        }).into_js_value();
        doc().add_event_listener_with_callback("keydown", key.unchecked_ref())?;
        if js_sys::Reflect::has(&doc(), &"fonts".into()).unwrap_or(false) {
            let _ = doc().fonts().add_event_listener_with_callback("loadingdone", &callback(||update(View::draw_flow)));
        }
        Ok(Self {
            plots: vec![], flow: None, series: None, live: false, pointer, _observers: observers,
            resize: ResizeObserver::new(resize.unchecked_ref()).ok(), intersection: IntersectionObserver::new(intersection.unchecked_ref()).ok()
        })
    }
    fn draw_flow(&mut self) -> Res {
        if let Some(g) = &mut self.flow{g.draw()?}Ok(())
    }
    fn redraw(&mut self, animate: bool) -> Res {
        for p in &mut self.plots {
            p.draw(self.series.clone(), animate, self.live)?
        }
        Ok(())
    }
    fn cleanup(&mut self) {
        let detach = |el: &Canvas| {
            if let Some(r) = &self.resize{r.unobserve(el)}
            if let Some(o) = &self.intersection{o.unobserve(el)}
        };
        self.plots.retain(|p| {
            if p.el.is_connected(){true}else {
                detach(&p.el);
                false
            }
        });
        if self.flow.as_ref().is_some_and(|g|!g.el.is_connected()){detach(&self.flow.take().unwrap().el)}
    }
    fn attach(&self, el: &Canvas) -> Res {
        for k in ["pointermove", "pointerdown", "pointercancel", "pointerleave", "pointerup"] {
            el.add_event_listener_with_callback(k, &self.pointer)?
        }
        if let Some(r) = &self.resize{r.observe(el)}
        Ok(())
    }
}

pub fn curves(series: Option<&Series>, live: bool) {
    update(|v| {
        v.cleanup();
        v.live = live;
        if let Some(data) = series{v.series=Some(Rc::new(data.clone()))}
        let els = doc().query_selector_all("canvas[data-series]")?;
        for i in 0..els.length() {
            let el: Canvas = els.get(i).unwrap().unchecked_into();
            if !v.plots.iter().any(|p|p.el==el) {
                let p = plots::Plot::new(el.clone(), v.intersection.is_none())?;
                v.attach(&el)?;
                if let Some(o) = &v.intersection{o.observe(&el)}
                v.plots.push(p)
            }
        }
        v.redraw(series.is_some())
    })
}

pub fn topology_draw(rows: Rows, labels: &str) {
    update(|v| {
        v.cleanup();
        let Some(el) = doc().get_element_by_id("ov-sankey")else{return Ok(())};
        let el: Canvas = el.unchecked_into();
        if v.flow.as_ref().is_none_or(|g|g.el!=el) {
            let g = flow::Flow::new(el.clone(), labels)?;
            v.attach(&el)?;
            v.flow = Some(g)
        }
        v.flow.as_mut().unwrap().set(rows);
        Ok(())
    })
}
