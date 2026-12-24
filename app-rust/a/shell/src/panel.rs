use crate::Listener;
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use web_sys::{Document, Element, Event, EventTarget, ResizeObserver, Window};

pub struct Panel {
    root: Element,
    window: Window,
    listeners: Vec<Listener>,
    timers: Vec<(i32, Closure<dyn FnMut()>)>,
    observers: Vec<(ResizeObserver, Closure<dyn FnMut()>)>,
    pub theme: Option<Box<dyn Fn()>>,
    pub teardown: Option<Box<dyn Fn()>>,
}

impl Panel {
    pub fn new(window: &Window, document: &Document) -> Result<Self, JsValue> {
        Ok(Self {
            root: document.document_element().ok_or("Missing document root")?,
            window: window.clone(),
            listeners: Vec::new(), timers: Vec::new(), observers: Vec::new(), theme: None, teardown: None,
        })
    }

    pub fn on(&mut self, target: &EventTarget, event: &'static str, handler: impl FnMut(Event) + 'static) -> Result<(), JsValue> {
        self.listeners.push(Listener::new(target, event, handler)?);
        Ok(())
    }

    pub fn every(&mut self, milliseconds: i32, handler: impl FnMut() + 'static) -> Result<(), JsValue> {
        let callback = Closure::new(handler);
        let timer = self.window.set_interval_with_callback_and_timeout_and_arguments_0(callback.as_ref().unchecked_ref(), milliseconds)?;
        self.timers.push((timer, callback));
        Ok(())
    }

    pub fn resize(&mut self, target: &Element, handler: impl FnMut() + 'static) -> Result<(), JsValue> {
        let callback = Closure::new(handler);
        let observer = ResizeObserver::new(callback.as_ref().unchecked_ref())?;
        observer.observe(target);
        self.observers.push((observer, callback));
        Ok(())
    }

    pub fn publish(&self) {
        for (name, value) in [
            ("data-sample-listeners", self.listeners.len()),
            ("data-sample-timers", self.timers.len()),
            ("data-sample-observers", self.observers.len()),
        ] {
            let _ = self.root.set_attribute(name, &value.to_string());
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.listeners.clear();
        for (id, _) in self.timers.drain(..) { self.window.clear_interval_with_handle(id); }
        for (observer, _) in self.observers.drain(..) { observer.disconnect(); }
        if let Some(teardown) = &self.teardown { teardown(); }
        self.publish();
    }
}

pub fn find(host: &Element, selector: &str) -> Result<Element, JsValue> {
    host.query_selector(selector)?.ok_or_else(|| JsValue::from_str(&format!("Missing element {selector}")))
}

pub fn attribute(element: &Element, name: &str, value: impl ToString) {
    let _ = element.set_attribute(name, &value.to_string());
}
