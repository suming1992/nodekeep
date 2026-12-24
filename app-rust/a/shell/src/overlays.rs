use crate::panel::{Panel, attribute, find};
use js_sys::Reflect;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlDialogElement, HtmlElement, KeyboardEvent, Window};

struct Floating {
    anchor: HtmlElement,
    surface: HtmlElement,
    native: bool,
    open: bool,
}

impl Floating {
    fn new(host: &Element, anchor: &str, surface: &str, mode: &str) -> Result<Self, JsValue> {
        let anchor = find(host, anchor)?.dyn_into::<HtmlElement>()?;
        let surface = find(host, surface)?.dyn_into::<HtmlElement>()?;
        let native = Reflect::get(&surface, &JsValue::from_str("showPopover"))?.is_function();
        if native {
            surface.set_attribute("popover", mode)?;
            surface.set_hidden(false);
        }
        attribute(&surface, "data-native", native);
        Ok(Self { anchor, surface, native, open: false })
    }

    fn show(&mut self, window: &Window) -> Result<(), JsValue> {
        if !self.open {
            if self.native { self.surface.show_popover()?; } else { self.surface.set_hidden(false); }
            self.open = true;
        }
        self.place(window);
        Ok(())
    }

    fn hide(&mut self) {
        if self.open {
            if self.native { let _ = self.surface.hide_popover(); } else { self.surface.set_hidden(true); }
            self.open = false;
        }
    }

    fn place(&self, window: &Window) {
        if !self.open { return; }
        let width = window.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(320.0);
        let height = window.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(480.0);
        let rect = self.anchor.get_bounding_client_rect();
        let style = self.surface.style();
        // A previous left offset can shrink the fixed element before it is measured.
        let _ = style.set_property("left", "0px");
        let _ = style.set_property("top", "0px");
        let surface = self.surface.get_bounding_client_rect();
        let x = rect.left().clamp(8.0, (width - surface.width() - 8.0).max(8.0));
        let below = rect.bottom() + 6.0;
        let y = if below + surface.height() + 8.0 <= height { below } else { rect.top() - surface.height() - 6.0 }
            .clamp(8.0, (height - surface.height() - 8.0).max(8.0));
        let _ = style.set_property("left", &format!("{x}px"));
        let _ = style.set_property("top", &format!("{y}px"));
    }
}

struct Overlays {
    window: Window,
    outer: HtmlDialogElement,
    inner: HtmlDialogElement,
    open_outer: HtmlElement,
    open_inner: HtmlElement,
    menu: Floating,
    tip: Floating,
}

impl Overlays {
    fn close_menu(&mut self, restore: bool) {
        self.menu.hide();
        attribute(&self.menu.anchor, "aria-expanded", "false");
        if restore { let _ = self.menu.anchor.focus(); }
    }

    fn shut(&mut self) {
        self.tip.hide();
        self.close_menu(false);
        if self.inner.open() { self.inner.close(); }
        if self.outer.open() { self.outer.close(); }
    }
}

pub fn mount(window: &Window, document: &Document, host: &Element) -> Result<Panel, JsValue> {
    host.set_inner_html(include_str!("overlays.html"));
    let outer = find(host, "#outer-dialog")?.dyn_into::<HtmlDialogElement>()?;
    let inner = find(host, "#inner-dialog")?.dyn_into::<HtmlDialogElement>()?;
    let open_outer = find(host, "#open-dialog")?.dyn_into::<HtmlElement>()?;
    let open_inner = find(host, "#open-inner")?.dyn_into::<HtmlElement>()?;
    let menu = Floating::new(host, "#menu-trigger", "#overlay-menu", "auto")?;
    let menu_trigger = menu.anchor.clone();
    let menu_surface = menu.surface.clone();
    let tip = Floating::new(host, "#hint-anchor", "#hint", "manual")?;
    let tip_anchor = tip.anchor.clone();
    let first_option = find(host, "[data-menu-value]")?.dyn_into::<HtmlElement>()?;
    let status = find(host, "#overlay-status")?;
    let state = Rc::new(RefCell::new(Overlays {
        window: window.clone(), outer: outer.clone(), inner: inner.clone(),
        open_outer: open_outer.clone(), open_inner: open_inner.clone(), menu, tip,
    }));
    let mut panel = Panel::new(window, document)?;
    for (trigger, dialog, target) in [
        (open_outer, outer.clone(), find(host, "#dialog-choice")?),
        (open_inner, inner.clone(), find(host, "#close-inner")?),
    ] {
        let inner = dialog.is_same_node(Some(&state.borrow().inner));
        let overlays = state.clone();
        let out = status.clone();
        let target = target.dyn_into::<HtmlElement>()?;
        panel.on(&trigger, "click", move |_| {
            let mut overlays = overlays.borrow_mut();
            if inner { overlays.close_menu(false); }
            overlays.tip.hide();
            let dialog = if inner { overlays.inner.clone() } else { overlays.outer.clone() };
            drop(overlays);
            let result = dialog.show_modal();
            if result.is_ok() {
                let _ = target.focus();
            } else {
                out.set_text_content(Some("This browser could not open the dialog."));
            }
        })?;
    }
    for (id, dialog) in [("#close-dialog", outer.clone()), ("#close-inner", inner.clone())] {
        let button = find(host, id)?;
        panel.on(&button, "click", move |_| dialog.close())?;
    }
    let overlays = state.clone();
    panel.on(&inner, "close", move |_| { let _ = overlays.borrow().open_inner.focus(); })?;
    let overlays = state.clone();
    panel.on(&outer, "close", move |_| {
        let mut overlays = overlays.borrow_mut();
        overlays.close_menu(false);
        overlays.tip.hide();
        let _ = overlays.open_outer.focus();
    })?;

    let overlays = state.clone();
    let out = status.clone();
    panel.on(&menu_trigger, "click", move |_| {
        let mut overlays = overlays.borrow_mut();
        if overlays.menu.open { overlays.close_menu(true); return; }
        let window = overlays.window.clone();
        if overlays.menu.show(&window).is_ok() {
            attribute(&overlays.menu.anchor, "aria-expanded", "true");
            drop(overlays);
            let _ = first_option.focus();
        } else {
            out.set_text_content(Some("The action menu could not open."));
        }
    })?;
    let overlays = state.clone();
    panel.on(&menu_surface, "toggle", move |_| {
        let mut overlays = overlays.borrow_mut();
        if overlays.menu.native && overlays.menu.surface.matches(":popover-open") == Ok(false) {
            overlays.menu.open = false;
            attribute(&overlays.menu.anchor, "aria-expanded", "false");
        }
    })?;
    let overlays = state.clone();
    let out = find(host, "#menu-choice")?;
    panel.on(&menu_surface, "click", move |event| {
        let value = event.target().and_then(|node| node.dyn_into::<Element>().ok()).and_then(|node| node.get_attribute("data-menu-value"));
        if let Some(value) = value {
            out.set_text_content(Some(&format!("Selected {value}.")));
            overlays.borrow_mut().close_menu(true);
        }
    })?;
    let overlays = state.clone();
    panel.on(document, "pointerdown", move |event| {
        let mut overlays = overlays.borrow_mut();
        if overlays.menu.open && !overlays.menu.native
            && let Some(node) = event.target().and_then(|target| target.dyn_into::<web_sys::Node>().ok())
            && !overlays.menu.anchor.contains(Some(&node)) && !overlays.menu.surface.contains(Some(&node))
        {
            overlays.close_menu(false);
        }
    })?;

    for name in ["pointerenter", "focus"] {
        let overlays = state.clone();
        panel.on(&tip_anchor, name, move |_| {
            let mut overlays = overlays.borrow_mut();
            let window = overlays.window.clone();
            let _ = overlays.tip.show(&window);
        })?;
    }
    let overlays = state.clone();
    panel.on(&tip_anchor, "pointerleave", move |_| {
        if !overlays.borrow().tip.anchor.matches(":focus").unwrap_or(false) {
            overlays.borrow_mut().tip.hide();
        }
    })?;
    let overlays = state.clone();
    panel.on(&tip_anchor, "blur", move |_| {
        if let Ok(mut overlays) = overlays.try_borrow_mut() { overlays.tip.hide(); }
    })?;
    let overlays = state.clone();
    panel.on(document, "keydown", move |event| {
        let key = event.unchecked_into::<KeyboardEvent>();
        if key.key() != "Escape" { return; }
        let mut overlays = overlays.borrow_mut();
        if overlays.menu.open {
            key.prevent_default();
            overlays.close_menu(true);
        } else if overlays.tip.open {
            key.prevent_default();
            overlays.tip.hide();
        }
    })?;
    for name in ["resize", "scroll"] {
        let overlays = state.clone();
        panel.on(window, name, move |_| {
            let overlays = overlays.borrow();
            overlays.menu.place(&overlays.window);
            overlays.tip.place(&overlays.window);
        })?;
    }
    panel.teardown = Some(Box::new(move || state.borrow_mut().shut()));
    panel.publish();
    Ok(panel)
}
