use crate::{browser::Listener, session::Session, traffic, settings::Language};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use web_sys::{CanvasRenderingContext2d as Canvas, Document, Element, HtmlCanvasElement, PointerEvent, ResizeObserver, Window};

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
        self.hover.set(Some(traffic::fraction(&self.canvas, x)));
        self.draw();
    }

    fn draw(&self) {
        let session = self.session.borrow();
        let m = &session.data.metrics;
        let samples = m.series[0].iter().zip(&m.series[1]).enumerate().map(|(i,(up,down))| traffic::Traffic {
            second:i as u32, upload:up.value, download:down.value,
        }).collect();
        let waiting = (!m.available).then(|| self.language.text("Waiting for traffic data", "等待流量数据"));
        traffic::Plot {
            window: &self.window, canvas: &self.canvas, ctx: &self.ctx, output: &self.output,
            border: "--border", separator: ",",
        }.draw(&samples, self.hover.get(), waiting);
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
