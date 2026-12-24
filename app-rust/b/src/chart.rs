use crate::{browser::Listener, session::{Session, Traffic}, settings::Language};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use web_sys::{CanvasRenderingContext2d as Canvas, Document, Element, HtmlCanvasElement, PointerEvent, ResizeObserver, Window};

const FRAME: [f64; 4] = [54.0, 12.0, 15.0, 28.0];

struct Plot {
    window: Window,
    canvas: HtmlCanvasElement,
    ctx: Canvas,
    output: Element,
    session: Rc<std::cell::RefCell<Session>>,
    language: Language,
    hover: Cell<Option<f64>>,
}

impl Plot {
    fn hover(&self, x: f64) {
        let rect = self.canvas.get_bounding_client_rect();
        let [left, _, right, _] = FRAME;
        let fraction = ((x - rect.left() - left) / (rect.width() - left - right).max(1.0)).clamp(0.0, 1.0);
        self.hover.set(Some(fraction));
        self.draw();
    }

    fn draw(&self) {
        let session = self.session.borrow();
        let points = &session.data.samples;
        let dpr = self.window.device_pixel_ratio().clamp(1.0, 3.0);
        let width = f64::from(self.canvas.client_width()).max(1.0);
        let height = f64::from(self.canvas.client_height()).max(1.0);
        let physical = [(width * dpr).round() as u32, (height * dpr).round() as u32];
        if self.canvas.width() != physical[0] || self.canvas.height() != physical[1] {
            self.canvas.set_width(physical[0]);
            self.canvas.set_height(physical[1]);
        }
        let [left, top, right, bottom] = FRAME;
        let plot_width = (width - left - right).max(1.0);
        let plot_height = (height - top - bottom).max(1.0);
        let ctx = &self.ctx;
        let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, width, height);
        let Some(last) = points.back().filter(|_| session.data.traffic_available) else {
            self.output.set_text_content(Some(self.language.text("Waiting for traffic data", "等待流量数据")));
            let _ = self.canvas.remove_attribute("data-latest");
            return;
        };
        let style = self.window.get_computed_style(&self.canvas).ok().flatten();
        let color = |name| style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
        let axis = points.iter().map(|p| p.upload.max(p.download)).max().unwrap_or(0).max(60_000);
        let axis = (axis as f64 / 20_000.0).ceil() * 20_000.0;
        let y = |value: f64| top + plot_height * (1.0 - value / axis);
        let x = |index: usize| left + plot_width * index as f64 / (points.len() - 1).max(1) as f64;
        ctx.set_font("12px system-ui");
        ctx.set_fill_style_str(&color("--text"));
        ctx.set_stroke_style_str(&color("--border"));
        ctx.set_line_width(1.0);
        for step in 0..=4 {
            let value = axis * f64::from(step) / 4.0;
            let y = y(value);
            ctx.begin_path();
            ctx.move_to(left, y);
            ctx.line_to(width - right, y);
            ctx.stroke();
            let _ = ctx.fill_text(&format!("{:.0} kB/s", value / 1000.0), 0.0, y + 4.0);
        }
        let first = points.front().expect("nonempty plot");
        let _ = ctx.fill_text(&format!("{} s", first.second), left, height - 7.0);
        let _ = ctx.fill_text(&format!("{} s", last.second), width - right - 34.0, height - 7.0);
        for (palette, value) in [
            ("--upload", (|p: &Traffic| p.upload) as fn(&Traffic) -> u64),
            ("--download", (|p: &Traffic| p.download) as fn(&Traffic) -> u64),
        ] {
            ctx.set_stroke_style_str(&color(palette));
            ctx.set_line_width(1.7);
            ctx.begin_path();
            for (index, sample) in points.iter().enumerate() {
                if index == 0 { ctx.move_to(x(index), y(value(sample) as f64)); }
                else { ctx.line_to(x(index), y(value(sample) as f64)); }
            }
            ctx.stroke();
        }
        let nearest = self.hover.get().map(|fraction| (fraction * (points.len() - 1) as f64).round() as usize);
        if let Some(index) = nearest {
            ctx.set_stroke_style_str(&color("--text"));
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.move_to(x(index), top);
            ctx.line_to(x(index), top + plot_height);
            ctx.stroke();
        }
        let point = nearest.map_or(last, |index| &points[index]);
        self.output.set_text_content(Some(&format!("{} s · ↑ {} B/s · ↓ {} B/s", point.second, point.upload, point.download)));
        let _ = self.canvas.set_attribute("data-latest", &format!("{},{},{}", last.second, last.upload, last.download));
    }
}

pub struct Chart {
    root: Element,
    plot: Rc<Plot>,
    timer: i32,
    observer: ResizeObserver,
    _callbacks: [Closure<dyn FnMut()>; 2],
    listeners: Vec<Listener>,
}

fn publish(root: &Element, value: [&str; 4]) {
    for (name, value) in ["canvas", "timer", "observer", "listeners"].into_iter().zip(value) {
        let _ = root.set_attribute(&format!("data-chart-{name}"), value);
    }
}

impl Chart {
    pub fn mount(window: &Window, document: &Document, view: &Element, session: Rc<std::cell::RefCell<Session>>, language: Language) -> Result<Self, JsValue> {
        let root = document.document_element().ok_or("Missing document root")?;
        let canvas = view.query_selector("canvas")?.ok_or("Missing traffic chart")?.dyn_into::<HtmlCanvasElement>()?;
        let output = view.query_selector("#traffic-reading")?.ok_or("Missing chart output")?;
        let ctx = canvas.get_context("2d")?.ok_or("Canvas 2D unavailable")?.dyn_into::<Canvas>()?;
        let plot = Rc::new(Plot { window: window.clone(), canvas, ctx, output, session, language, hover: Cell::new(None) });
        let mut listeners = Vec::new();
        for name in ["pointermove", "pointerdown"] {
            let target = plot.clone();
            listeners.push(Listener::new(&plot.canvas, name, move |event| {
                target.hover(f64::from(event.unchecked_into::<PointerEvent>().client_x()));
            })?);
        }
        let target = plot.clone();
        listeners.push(Listener::new(&plot.canvas, "pointerleave", move |_| {
            target.hover.set(None);
            target.draw();
        })?);
        let target = plot.clone();
        let resize = Closure::<dyn FnMut()>::new(move || target.draw());
        let observer = ResizeObserver::new(resize.as_ref().unchecked_ref())?;
        let doc = document.clone();
        let target = plot.clone();
        let tick = Closure::<dyn FnMut()>::new(move || { if !doc.hidden() { target.draw(); } });
        let timer = window.set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 1_000)?;
        observer.observe(&plot.canvas);
        plot.draw();
        publish(&root, ["1", "1", "1", "3"]);
        Ok(Self { root, plot, timer, observer, _callbacks: [tick, resize], listeners })
    }
}

impl Drop for Chart {
    fn drop(&mut self) {
        self.plot.window.clear_interval_with_handle(self.timer);
        self.observer.disconnect();
        self.listeners.clear();
        self.plot.canvas.set_width(0);
        self.plot.canvas.set_height(0);
        publish(&self.root, ["0"; 4]);
    }
}
