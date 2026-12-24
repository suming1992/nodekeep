use crate::panel::{Panel, attribute, find};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, Event, FocusOptions, HtmlElement, KeyboardEvent, PointerEvent, Window};

const ROW_HEIGHT: i32 = 48;

enum Input {
    Pointer { id: i32, start: f64, last: f64, moved: bool },
    Keyboard,
}

struct Drag {
    item: usize,
    snapshot: Vec<usize>,
    input: Input,
    scroll_top: i32,
}

struct Reorder {
    scroller: HtmlElement,
    list: Element,
    status: Element,
    items: Vec<Element>,
    handles: Vec<HtmlElement>,
    names: Vec<String>,
    order: Vec<usize>,
    drag: Option<Drag>,
}

impl Reorder {
    fn position(&self, item: usize) -> usize {
        self.order.iter().position(|&id| id == item).expect("item always in list")
    }

    fn start(&mut self, item: usize, input: Input) {
        if self.drag.is_some() { return; }
        self.drag = Some(Drag { item, snapshot: self.order.clone(), input, scroll_top: self.scroller.scroll_top() });
        attribute(&self.items[item], "data-moving", "");
        attribute(&self.handles[item], "aria-pressed", "true");
        self.announce("Picked up", item);
    }

    fn announce(&self, action: &str, item: usize) {
        let pos = self.position(item) + 1;
        self.status.set_text_content(Some(&format!("{action} {}. Position {pos} of {}.", self.names[item], self.items.len())));
    }

    fn focus(&self, item: usize) {
        let options = FocusOptions::new();
        options.set_prevent_scroll(true);
        let _ = self.handles[item].focus_with_options(&options);
    }

    fn move_to(&mut self, position: usize) {
        let Some(drag) = &self.drag else { return; };
        let item = drag.item;
        let keyboard = matches!(drag.input, Input::Keyboard);
        let old = self.position(item);
        if old == position { return; }
        self.order.remove(old);
        self.order.insert(position, item);
        let next = self.order.get(position + 1).map(|&id| self.items[id].as_ref());
        let _ = self.list.insert_before(&self.items[item], next);
        if keyboard {
            self.focus(item);
            let top = position as i32 * ROW_HEIGHT;
            let scroll = self.scroller.scroll_top();
            let viewport = self.scroller.client_height();
            if top < scroll { self.scroller.set_scroll_top(top); }
            if top + ROW_HEIGHT > scroll + viewport { self.scroller.set_scroll_top(top + ROW_HEIGHT - viewport); }
        }
        self.announce("Moved", item);
    }

    fn finish(&mut self, cancelled: bool) {
        let Some(drag) = self.drag.take() else { return; };
        let _ = self.items[drag.item].remove_attribute("data-moving");
        attribute(&self.handles[drag.item], "aria-pressed", "false");
        if cancelled {
            self.order = drag.snapshot;
            for &item in &self.order { let _ = self.list.append_child(&self.items[item]); }
        }
        match drag.input {
            Input::Keyboard => self.focus(drag.item),
            Input::Pointer { id, .. } => {
                if self.scroller.has_pointer_capture(id) { let _ = self.scroller.release_pointer_capture(id); }
            }
        }
        if cancelled { self.scroller.set_scroll_top(drag.scroll_top); }
        self.announce(if cancelled { "Cancelled. Restored" } else { "Placed" }, drag.item);
    }

    fn target(&mut self, y: f64) {
        let rect = self.scroller.get_bounding_client_rect();
        let local = y - rect.top() - f64::from(self.scroller.client_top()) + f64::from(self.scroller.scroll_top());
        let position = (local / f64::from(ROW_HEIGHT)).floor() as usize;
        self.move_to(position.min(self.order.len() - 1));
    }

    fn pointer_move(&mut self, pointer: &PointerEvent) {
        let Some(Drag { input: Input::Pointer { id, start, last, moved }, .. }) = &mut self.drag else { return; };
        if *id != pointer.pointer_id() { return; }
        *last = f64::from(pointer.client_y());
        *moved |= (*last - *start).abs() >= 6.0;
        let target = (*moved).then_some(*last);
        if let Some(target) = target { self.target(target); }
    }

    fn autoscroll(&mut self) {
        let Some(Drag { input: Input::Pointer { last, moved: true, .. }, .. }) = &self.drag else { return; };
        let y = *last;
        let rect = self.scroller.get_bounding_client_rect();
        let top = (rect.top() + 35.0 - y).clamp(0.0, 35.0);
        let bottom = (y - rect.bottom() + 35.0).clamp(0.0, 35.0);
        let delta = ((bottom - top) * 0.34).round() as i32;
        let before = self.scroller.scroll_top();
        if delta != 0 {
            self.scroller.set_scroll_top(before + delta);
            if self.scroller.scroll_top() != before { self.target(y); }
        }
    }

    fn keyboard(&mut self, event: KeyboardEvent) {
        let key = event.key();
        if key == "Escape" && self.drag.is_some() {
            self.finish(true);
            event.prevent_default();
            return;
        }
        if let Some(Drag { item, input: Input::Keyboard, .. }) = &self.drag {
            let index = self.position(*item);
            match key.as_str() {
                "ArrowUp" => self.move_to(index.saturating_sub(1)),
                "ArrowDown" => self.move_to((index + 1).min(self.order.len() - 1)),
                "Home" => self.move_to(0),
                "End" => self.move_to(self.order.len() - 1),
                " " | "Enter" if !event.repeat() => self.finish(false),
                "Tab" => { self.finish(true); return; }
                _ => return,
            }
            event.prevent_default();
        } else if !event.repeat() && matches!(key.as_str(), " " | "Enter")
            && let Some(item) = handle(&event)
        {
            self.start(item, Input::Keyboard);
            event.prevent_default();
        }
    }
}

fn handle(event: &Event) -> Option<usize> {
    event.target()?.dyn_into::<Element>().ok()?.closest("[data-handle]").ok()??.get_attribute("data-handle")?.parse().ok()
}

pub fn mount(window: &Window, document: &Document, host: &Element) -> Result<Panel, JsValue> {
    host.set_inner_html(include_str!("reorder.html"));
    let scroller = find(host, ".reorder-scroll")?.dyn_into::<HtmlElement>()?;
    let list = find(host, "ol")?;
    let status = find(host, "#reorder-status")?;
    let mut names = ["Traffic", "Network", "Topology", "Earth", "Connection history"].map(str::to_owned).to_vec();
    names.extend((6..=24).map(|i| format!("Sample {i}")));
    let mut items = Vec::with_capacity(names.len());
    let mut handles = Vec::with_capacity(names.len());
    for (id, name) in names.iter().enumerate() {
        let row = document.create_element("li")?;
        attribute(&row, "data-item", id);
        let button = document.create_element("button")?.dyn_into::<HtmlElement>()?;
        attribute(&button, "type", "button");
        attribute(&button, "data-handle", id);
        attribute(&button, "aria-pressed", "false");
        attribute(&button, "aria-label", format!("Move {name}"));
        button.set_text_content(Some("↕"));
        row.append_child(&button)?;
        let label = document.create_element("span")?;
        label.set_text_content(Some(name));
        row.append_child(&label)?;
        list.append_child(&row)?;
        items.push(row);
        handles.push(button);
    }
    let order = (0..names.len()).collect();
    let state = Rc::new(RefCell::new(Reorder { scroller: scroller.clone(), list, status, items, handles, names, order, drag: None }));
    let mut panel = Panel::new(window, document)?;
    let drag = state.clone();
    panel.on(&scroller, "pointerdown", move |event| {
        let Some(item) = handle(&event) else { return; };
        let mut drag = drag.borrow_mut();
        let event = event.unchecked_into::<PointerEvent>();
        let id = event.pointer_id();
        if drag.drag.is_none() && event.is_primary() && event.button() == 0 && drag.scroller.set_pointer_capture(id).is_ok() {
            let y = f64::from(event.client_y());
            drag.start(item, Input::Pointer { id, start: y, last: y, moved: false });
            event.prevent_default();
        }
    })?;
    let drag = state.clone();
    panel.on(&scroller, "pointermove", move |event| drag.borrow_mut().pointer_move(&event.unchecked_into()))?;
    for (event, cancel) in [("pointerup", false), ("pointercancel", true), ("lostpointercapture", true)] {
        let drag = state.clone();
        panel.on(&scroller, event, move |event| {
            let mut drag = drag.borrow_mut();
            let id = event.unchecked_into::<PointerEvent>().pointer_id();
            if matches!(drag.drag, Some(Drag { input: Input::Pointer { id: active, .. }, .. }) if id == active) {
                drag.finish(cancel);
            }
        })?;
    }
    let drag = state.clone();
    panel.on(document, "keydown", move |event| drag.borrow_mut().keyboard(event.unchecked_into()))?;
    let drag = state.clone();
    panel.on(window, "blur", move |_| drag.borrow_mut().finish(true))?;
    panel.every(16, move || state.borrow_mut().autoscroll())?;
    panel.publish();
    Ok(panel)
}
