//! Browser controls shared by pages. The owning page supplies values and persists changes.
use js_sys::Date;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, Event, HtmlDialogElement, HtmlElement, HtmlSelectElement, KeyboardEvent, MouseEvent, TouchEvent};

type Result<T = ()> = std::result::Result<T, JsValue>;

pub struct Choice {
    pub value: String,
    label: String,
    group: Option<String>,
    disabled: bool,
}

pub enum Action {
    Select(String, String),
    History(String),
    Delete(String, usize),
    Handled,
    Pass,
}

struct Floating {
    anchor: HtmlElement,
    panel: HtmlElement,
    tip: bool,
}

impl Drop for Floating {
    fn drop(&mut self) {
        let _ = self.panel.hide_popover();
        // Keep only the inert visual during the popover exit transition.
        if !self.tip && let Some(win) = self.panel.owner_document().and_then(|d| d.default_view()) {
            self.panel.set_id("");
            let _ = self.panel.set_attribute("inert","");
            if let Ok(options) = self.panel.query_selector_all("[id]") {
                for i in 0..options.length() {
                    if let Some(node) = options.item(i) { node.unchecked_ref::<Element>().set_id(""); }
                }
            }
            let panel = self.panel.clone();
            let remove = wasm_bindgen::closure::Closure::once_into_js(move || panel.remove());
            if win.set_timeout_with_callback_and_timeout_and_arguments_0(remove.unchecked_ref(),130).is_err() {
                self.panel.remove();
            }
        } else {
            self.panel.remove();
        }
        if self.tip {
            let _ = self.anchor.remove_attribute("aria-describedby");
        } else {
            let _ = self.anchor.set_attribute("aria-expanded","false");
            let _ = self.anchor.remove_attribute("aria-activedescendant");
            let _ = self.anchor.remove_attribute("aria-controls");
        }
    }
}

impl Floating {
    fn new(anchor: &Element, tip: bool) -> Result<Self> {
        let doc = anchor.owner_document().ok_or("unmounted control")?;
        let panel = doc.create_element("div")?.dyn_into::<HtmlElement>()?;
        panel.set_popover(Some("manual"))?;
        panel.set_class_name(if tip {"ui-tip"} else {"ui-menu"});
        panel.set_id(if tip {"ui-tip"} else {"ui-menu"});
        panel.set_attribute("role",if tip {"tooltip"} else {"listbox"})?;
        if tip {
            if anchor.matches("#primary-nav a")? {
                // The link already has the same localized accessible name.
                panel.set_attribute("aria-hidden","true")?;
            } else {
                anchor.set_attribute("aria-describedby","ui-tip")?;
            }
        } else {
            anchor.set_attribute("aria-controls","ui-menu")?;
            anchor.set_attribute("aria-expanded","true")?;
        }
        let host = anchor.closest("dialog,[data-control-host]")?.ok_or("missing floating host")?;
        if tip { anchor.after_with_node_1(&panel)?; }
        else { host.append_child(&panel)?; }
        Ok(Self { anchor: anchor.clone().unchecked_into(), panel, tip })
    }

    fn place(&self) -> Result {
        let rect = self.anchor.get_bounding_client_rect();
        let root = self.anchor.owner_document().and_then(|doc| doc.document_element()).ok_or("detached")?;
        let (mut left,mut top,mut right,mut bottom) = (8.,8.,root.client_width() as f64-8.,root.client_height() as f64-8.);
        if self.tip {
            let mut parent = if self.anchor.closest("#rail")?.is_some() { None } else { self.anchor.parent_element() };
            while let Some(el) = parent {
                if el.scroll_height() > el.client_height() || el.tag_name() == "DIALOG" {
                    let bounds = el.get_bounding_client_rect();
                    left = f64::max(left,bounds.left()+8.);
                    right = right.min(bounds.right()-8.);
                    top = f64::max(top,bounds.top()+8.);
                    bottom = bottom.min(bounds.bottom()-8.);
                }
                parent = el.parent_element();
            }
        }
        let below = bottom - rect.bottom() - 4.;
        let above = rect.top() - top - 4.;
        let style = self.panel.style();
        let px = |key: &str,n: f64| style.set_property(key,&format!("{n}px"));
        let available = (right-left).max(1.);
        let history = self.panel.has_attribute("data-history");
        px("max-width", if self.tip { available.min(350.) } else { available })?;
        if !self.tip {
            px("min-width",if self.anchor.id()=="cn-tab-all" {rect.width().max(128.)} else {rect.width()}.min(available))?;
            if history { px("width",rect.width().min(available))?; }
        }
        if self.tip {
            // Measure without the height clamp. The arrow contributes to
            // scrollHeight, so it must not turn a fitting tip into a scroller.
            let scroll = self.panel.scroll_top();
            style.set_property("max-height","none")?;
            if self.panel.get_bounding_client_rect().height() > bottom-top {
                // A short dialog can leave less than one line. The popover
                // lives in the top layer and can use the full viewport.
                top = 8.;
                bottom = root.client_height() as f64 - 8.;
                self.panel.set_attribute("tabindex","0")?;
            } else {
                self.panel.remove_attribute("tabindex")?;
            }
            px("max-height",(bottom-top).max(1.))?;
            self.panel.set_scroll_top(scroll);
        }
        else {
            let cap = above.max(below).max(80.).min(bottom-top);
            px("max-height",if history { cap.min(256.) } else { cap.max(1.) })?;
        }
        let size = self.panel.get_bounding_client_rect();
        let (w,h) = (size.width(),size.height());
        let up = if self.tip { above >= h+4. || above > below } else { below < h && above > below };
        let mut x = rect.left();
        let mut y = if up { rect.top()-h-4. } else { rect.bottom()+4. };
        if self.tip {
            let cx = rect.left()+rect.width()/2.;
            let cy = rect.top()+rect.height()/2.;
            let gap = if self.anchor.id().starts_with("ov-g") || self.anchor.matches("#primary-nav a")? { 10. } else { 8. };
            let side = if self.anchor.has_attribute("data-tip-right") && right-rect.right() >= w+gap {
                x=rect.right()+gap;
                y=cy-h/2.;
                "right"
            } else {
                x=cx-w/2.;
                y=if up { rect.top()-h-8. } else { rect.bottom()+8. };
                if up { "above" } else { "below" }
            };
            self.panel.set_attribute("data-side",side)?;
            x=x.clamp(left,(right-w).max(left));
            y=y.clamp(top,(bottom-h).max(top));
            px("--tip-x",cx-x)?;
            px("--tip-y",cy-y)?;
        }
        px("left",x.max(left).min((right-size.width()).max(left)))?;
        px("top",y.max(top).min((bottom-size.height()).max(top)))?;
        Ok(())
    }
}

struct Menu {
    floating: Floating,
    values: Vec<Choice>,
    index: usize,
    history: bool,
    prefix: String,
    typed: f64,
}

impl Menu {
    fn highlight(&mut self, index: usize) -> Result {
        let panel = &self.floating.panel;
        if let Some(old) = panel.query_selector("[data-active]")? { old.remove_attribute("data-active")?; }
        self.index = index;
        let id = format!("ui-choice-{index}");
        let el = panel.query_selector(&format!("#{id}"))?.ok_or("missing option")?.dyn_into::<HtmlElement>()?;
        el.set_attribute("data-active","")?;
        self.floating.anchor.set_attribute("aria-activedescendant",&id)?;
        let y = el.offset_top();
        if y < panel.scroll_top() { panel.set_scroll_top(y); }
        else if y + el.offset_height() > panel.scroll_top() + panel.client_height() {
            panel.set_scroll_top(y + el.offset_height() - panel.client_height());
        }
        Ok(())
    }

    fn step(&mut self, forward: bool, boundary: bool) -> Result {
        let n = self.values.len();
        let start = if !boundary { self.index } else if forward { n-1 } else { 0 };
        for i in 1..=n {
            let next = if forward { (start+i)%n } else { (start+n-i)%n };
            if !self.values[next].disabled { return self.highlight(next); }
        }
        Ok(())
    }

    fn find(&mut self, key: &str) -> Result {
        let now = Date::now();
        if now - self.typed > 500. { self.prefix.clear(); }
        self.typed = now;
        self.prefix.push_str(&key.to_lowercase());
        for i in 1..=self.values.len() {
            let index = (self.index+i)%self.values.len();
            let choice = &self.values[index];
            if !choice.disabled && choice.label.to_lowercase().starts_with(&self.prefix) {
                return self.highlight(index);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Controls {
    menu: Option<Menu>,
    tip: Option<Floating>,
    drag: Option<(f64,f64,f64,bool)>,
}

pub fn enhance(doc: &Document, select: &HtmlSelectElement, name: &str) -> Result {
    let button = doc.create_element("button")?;
    button.set_attribute("type","button")?;
    button.set_id(&format!("{}-trigger", select.id()));
    button.set_class_name("ui-select");
    button.set_attribute("data-select",&select.id())?;
    button.set_attribute("aria-label",name)?;
    button.set_attribute("role","combobox")?;
    button.set_attribute("aria-expanded","false")?;
    button.set_attribute("aria-haspopup","listbox")?;
    select.set_hidden(true);
    select.parent_element().ok_or("detached selector")?.insert_before(&button,Some(select))?;
    sync(select)
}

pub fn sync(select: &HtmlSelectElement) -> Result {
    let Some(button) = select.previous_element_sibling() else { return Ok(()); };
    let label = select.query_selector("option:checked")?.and_then(|el| el.text_content()).unwrap_or_default();
    if button.text_content().as_deref() != Some(&label) { button.set_text_content(Some(&label)); }
    button.toggle_attribute_with_force("disabled",select.disabled())?;
    Ok(())
}

impl Controls {
    // Safari doesn't focus buttons on mouse click. Run before borrowing the
    // controls or session: focus can synchronously commit a search on blur.
    pub fn activate_trigger(target: &Element) -> Result<bool> {
        let Some(target) = target.closest("button[data-select],button[data-open-dialog],button[aria-haspopup=dialog]")?
            else { return Ok(false); };
        target.dyn_ref::<HtmlElement>().ok_or("invalid trigger")?.focus()?;
        let Some(id) = target.get_attribute("data-open-dialog") else { return Ok(false); };
        let document = target.owner_document().ok_or("unmounted trigger")?;
        let dialog = document.get_element_by_id(&id).ok_or("missing dialog")?.dyn_into::<HtmlDialogElement>()?;
        // Focus the opener before showModal so the native dialog restores it
        // on close, backdrop click, swipe and Escape alike.
        dialog.show_modal()?;
        dialog.focus()?;
        if let Some(window) = document.default_view() {
            let focus = wasm_bindgen::closure::Closure::once_into_js(move || {
                if dialog.open() && !dialog.matches(":focus-within").unwrap_or(true) { let _ = dialog.focus(); }
            });
            window.request_animation_frame(focus.unchecked_ref())?;
        }
        Ok(true)
    }

    pub fn dialog_closed(&mut self, dialog: &Element) {
        // A queued close event may arrive after the next showModal.
        if !dialog.has_attribute("open") { self.dismiss(); }
    }

    fn close_dialog(&mut self, dialog: &HtmlDialogElement) {
        self.dismiss();
        if dialog.id()=="px-mobile"{crate::ui::dismiss_panel(dialog)}else{dialog.close()}
    }

    pub fn reposition(&self) -> Result {
        if let Some(menu) = &self.menu { menu.floating.place()?; }
        if let Some(tip) = &self.tip {
            let text = tip.anchor.get_attribute("data-tip");
            if tip.panel.text_content()!=text { tip.panel.set_text_content(text.as_deref()); }
            tip.place()?;
        }
        Ok(())
    }

    pub fn clamp_active(&mut self, index: usize) -> Result {
        if let Some(menu) = self.menu.as_mut() {
            menu.highlight(index.min(menu.values.len()-1))?;
        }
        Ok(())
    }

    pub fn dismiss(&mut self) { self.menu = None; self.tip = None; }

    pub fn hide_navigation_tip(&mut self) {
        if self.tip.as_ref().is_some_and(|tip| tip.anchor.matches("#primary-nav a").unwrap_or(false)) {
            self.tip = None;
        }
    }

    pub fn navigation_tip(&mut self, link: &Element, event: &Event) -> Result {
        let show = match event.type_().as_str() {
            "pointerover" => event.dyn_ref::<web_sys::PointerEvent>().is_some_and(|e| e.pointer_type()=="mouse"),
            "focusin" => link.matches(":focus-visible")?,
            _ => false,
        };
        if !show || !link.has_attribute("data-tip") {
            self.hide_navigation_tip();
            return Ok(());
        }
        self.tip = None;
        let tip = Floating::new(link,true)?;
        tip.panel.set_text_content(link.get_attribute("data-tip").as_deref());
        tip.panel.show_popover()?;
        tip.place()?;
        self.tip = Some(tip);
        Ok(())
    }
    pub fn update_choices(&mut self,anchor:&Element,choices:&[String])->Result {
        if self.menu.as_ref().is_some_and(|m|m.floating.anchor.is_same_node(Some(anchor))&&m.values.iter().map(|v|&v.value).eq(choices)){return Ok(())}
        self.open(anchor,Some(choices),"")
    }
    pub fn opened(&self, id: &str) -> bool {
        self.menu.as_ref().is_some_and(|m| m.floating.anchor.id() == id)
    }

    pub fn open(&mut self, anchor: &Element, history: Option<&[String]>, delete: &str) -> Result {
        self.dismiss();
        let doc = anchor.owner_document().ok_or("detached")?;
        let mut values = Vec::new();
        let selected;
        if let Some(items) = history {
            selected = anchor.unchecked_ref::<web_sys::HtmlInputElement>().value();
            for text in items {
                values.push(Choice { value: text.clone(), label: text.clone(), disabled: false, group: None });
            }
        } else {
            let id = anchor.get_attribute("data-select").ok_or("no select")?;
            let select = doc.get_element_by_id(&id).ok_or("no model")?.dyn_into::<HtmlSelectElement>()?;
            if select.disabled() { return Ok(()); }
            selected = select.value();
            let options = select.query_selector_all("option")?;
            for i in 0..options.length() {
                let item: Element = options.item(i).unwrap().unchecked_into();
                let group = item.closest("optgroup")?;
                values.push(Choice {
                    value: item.get_attribute("value").unwrap_or_default(),
                    label: item.text_content().unwrap_or_default(),
                    disabled: item.has_attribute("disabled") || group.as_ref().is_some_and(|g| g.has_attribute("disabled")),
                    group: group.and_then(|g| g.get_attribute("label")),
                });
            }
        }
        let Some(index) = values.iter().position(|o| o.value == selected && !o.disabled)
            .or_else(|| values.iter().position(|o| !o.disabled)) else { return Ok(()); };
        let floating = Floating::new(anchor,false)?;
        let panel = &floating.panel;
        panel.set_attribute("data-for", &anchor.id())?;
        let mut group = None;
        panel.toggle_attribute_with_force("data-history",history.is_some())?;
        for (i,choice) in values.iter().enumerate() {
            if group != choice.group {
                group = choice.group.clone();
                if let Some(name) = &group {
                    let heading = doc.create_element("strong")?;
                    heading.set_text_content(Some(name));
                    panel.append_child(&heading)?;
                }
            }
            let row = doc.create_element("div")?;
            row.set_attribute("role","option")?;
            row.set_id(&format!("ui-choice-{i}"));
            row.set_attribute("data-option",&i.to_string())?;
            if matches!(anchor.id().as_str(),"default-theme-trigger"|"dark-theme-trigger"|"st-base-trigger"){
                row.set_attribute("data-swatch",&choice.value)?;
            }
            row.set_attribute("aria-selected",if choice.value == selected {"true"} else {"false"})?;
            row.set_attribute("aria-disabled",if choice.disabled {"true"} else {"false"})?;
            let text = doc.create_element("span")?;
            text.set_text_content(Some(&choice.label));
            row.append_child(&text)?;
            if choice.value == selected {
                let check = doc.create_element("i")?;
                check.set_inner_html(crate::icons::CHECK);
                row.append_child(&check)?;
            }
            if history.is_some()&&!delete.is_empty() {
                let remove = doc.create_element("button")?;
                remove.set_attribute("aria-label",&format!("{delete}: {}",choice.label))?;
                remove.set_attribute("data-delete","")?;
                remove.set_attribute("type","button")?;
                remove.set_inner_html(crate::icons::X_MARK);
                row.append_child(&remove)?;
            }
            panel.append_child(&row)?;
        }
        panel.show_popover()?;
        floating.place()?;
        let mut menu = Menu { floating, values,index,history:history.is_some(),typed:0.,prefix:String::new() };
        menu.highlight(index)?;
        self.menu = Some(menu);
        Ok(())
    }

    fn choose(&mut self,index:usize,delete:bool) -> Result<Action> {
        let Some(menu) = &self.menu else { return Ok(Action::Pass); };
        let Some(choice) = menu.values.get(index).filter(|v| !v.disabled) else { return Ok(Action::Handled); };
        let value = choice.value.clone();
        let anchor = menu.floating.anchor.clone();
        let action = if delete { Action::Delete(value,index) } else if menu.history { Action::History(value) }
            else { Action::Select(anchor.get_attribute("data-select").unwrap_or_default(),value) };
        self.menu = None;
        anchor.focus()?;
        Ok(action)
    }

    pub fn event(&mut self, target: &Element, event: &Event) -> Result<Action> {
        let kind = event.type_();
        let option = target.closest("[data-option]")?;
        if let Some(row) = option {
            if kind == "mousedown" { event.prevent_default(); return Ok(Action::Handled); }
            let index: usize = row.get_attribute("data-option").and_then(|s| s.parse().ok()).unwrap_or_default();
            if kind == "pointermove" && let Some(menu) = self.menu.as_mut()
                && menu.index != index && menu.values.get(index).is_some_and(|item| !item.disabled) {
                menu.highlight(index)?;
            }
            if kind == "click" {
                return self.choose(index,target.has_attribute("data-delete"));
            }
        }
        if kind == "focusin" && target.id() != "ui-tip" && !target.has_attribute("data-tip") {
            self.tip = None;
        }
        if (kind == "mouseover" || kind == "focusin" && target.matches(":focus-visible")?
            || target.id()=="ov-help" && matches!(kind.as_str(),"click"|"focusin"))
            && target.has_attribute("data-tip") && self.tip.as_ref().is_none_or(|t| !t.anchor.is_same_node(Some(target))) {
            self.tip = None;
            let tip = Floating::new(target,true)?;
            tip.panel.set_text_content(target.get_attribute("data-tip").as_deref());
            if let Some(value)=target.get_attribute("data-tip-value"){
                let mark=target.owner_document().unwrap().create_element("span")?;
                mark.set_class_name(&target.get_attribute("data-tone").unwrap_or_default());
                mark.set_text_content(Some(&value));
                tip.panel.append_child(&mark)?;
            }
            if let Some(delay)=target.get_attribute("data-delay"){
                tip.panel.style().set_property("animation",&format!("ui-delay {delay}ms step-end"))?;
            }
            tip.panel.show_popover()?;
            tip.place()?;
            self.tip = Some(tip);
        }
        if kind=="focusout" && target.id()=="ov-help" { self.tip=None; }
        if kind == "mouseout" && target.has_attribute("data-tip")
            && self.tip.as_ref().is_some_and(|t| !t.panel.has_attribute("tabindex")) { self.tip = None; }
        if kind == "click" && target.closest("[data-close-dialog]")?.is_some()
            && let Some(dialog) = target.closest("dialog")? {
            self.close_dialog(dialog.unchecked_ref());
            return Ok(Action::Handled);
        }
        if kind == "click" && target.tag_name() == "DIALOG" {
            let r = target.get_bounding_client_rect();
            let mouse = event.unchecked_ref::<MouseEvent>();
            let (x,y) = (mouse.client_x() as f64,mouse.client_y() as f64);
            if x<r.left() || x>r.right() || y<r.top() || y>r.bottom() {
                self.close_dialog(target.unchecked_ref());
            }
        }
        if kind.starts_with("touch") && target.id()!="ui-tip" { self.touch(target,event.unchecked_ref())?; }
        if kind != "keydown" { return Ok(Action::Pass); }
        let key = event.unchecked_ref::<KeyboardEvent>();
        if key.is_composing() || key.key_code() == 229 {
            if target.has_attribute("data-select") { event.prevent_default(); }
            return Ok(Action::Handled);
        }
        let name = key.key();
        if name == "Tab" && self.tip.as_ref().is_some_and(|t| t.panel.has_attribute("tabindex")) {
            return Ok(Action::Pass);
        }
        if name == "Escape" || name == "Tab" {
            if name == "Escape" && self.menu.as_ref().is_some_and(|m| m.history) {
                event.stop_propagation();
                event.prevent_default();
            }
            self.dismiss();
            return Ok(Action::Pass);
        }
        if name == "Enter" && target.tag_name() == "DIALOG" {
            target.dispatch_event(&Event::new("dialog-enter")?)?;
            return Ok(Action::Handled);
        }
        let Some(menu) = self.menu.as_mut().filter(|m| m.floating.anchor.id()==target.id()) else { return Ok(Action::Pass); };
        match name.as_str() {
            "ArrowUp" | "ArrowDown" => menu.step(name=="ArrowDown",false)?,
            "Home" | "End" if !menu.history => menu.step(name=="Home",true)?,
            "Enter" | " " if name=="Enter" || !menu.history => {
                event.prevent_default();
                event.stop_propagation();
                let i = menu.index;
                return self.choose(i,false);
            }
            _ if !menu.history && !key.ctrl_key() && !key.alt_key() && !key.meta_key() && name.chars().count()==1 => menu.find(&name)?,
            _ => return Ok(Action::Pass),
        }
        event.prevent_default();
        Ok(Action::Handled)
    }

    fn touch(&mut self, target:&Element, event:&TouchEvent) -> Result {
        if target.closest("[data-sort-item]")?.is_some() {return Ok(())}
        let Some(el) = target.closest("dialog")? else { return Ok(()); };
        let dialog = el.unchecked_ref::<HtmlDialogElement>();
        let style = dialog.style();
        let touches = event.touches();
        if touches.length()>1 || event.type_()=="touchcancel" {
            self.drag=None;
            style.remove_property("translate")?;
        } else if event.type_()=="touchstart" {
            if dialog.owner_document().and_then(|d| d.document_element()).is_some_and(|r| r.client_width()>=768) { return Ok(()); }
            let mut ancestor=Some(target.clone());
            while let Some(node)=ancestor {
                if node.scroll_top()>0 { return Ok(()); }
                if node==el { break; }
                ancestor=node.parent_element();
            }
            if let Some(t)=touches.item(0) {
                self.drag=Some((t.client_x() as f64,t.client_y() as f64,Date::now(),false));
            }
        } else if let Some((x,y,start,active))=self.drag {
            let Some(t)=event.changed_touches().item(0) else { return Ok(()); };
            let dy=t.client_y() as f64-y;
            if event.type_()=="touchmove" {
                let dx=(t.client_x() as f64-x).abs();
                if !active && dy.abs().max(dx)<10. { return Ok(()); }
                if !active && dy<dx*1.2 { self.drag=None; return Ok(()); }
                self.drag=Some((x,y,start,true));
                event.prevent_default();
                style.set_property("translate",&format!("0 {}px",dy.max(0.)))?;
            } else if event.type_()=="touchend" {
                self.drag=None;
                style.remove_property("translate")?;
                if active && (dy >= (dialog.client_height() as f64*0.2).clamp(72.,120.) ||
                    (dy>=48. && dy/(Date::now()-start).max(1.)>=0.5)) {
                    self.close_dialog(dialog);
                }
            }
        }
        Ok(())
    }
}

/// Pending input is separate from the chosen value. Cancelling a clear or
/// deleting a menu row must not resurrect it on the next blur.
#[derive(Default)]
pub struct History {
    pending: std::cell::Cell<bool>,
    pub composing: std::cell::Cell<bool>,
}

impl History {
    pub fn pending(&self, dirty: bool) { self.pending.set(dirty); }

    pub fn commit(&self, input: &str, values: &mut Option<Vec<String>>) -> bool {
        if self.composing.get() || !self.pending.replace(false) { return false; }
        let value: String = js_sys::JsString::from(input).trim().into();
        if value.is_empty() { return false; }
        let history = values.get_or_insert_default();
        history.retain(|item| item != &value);
        history.insert(0,value);
        history.truncate(20);
        true
    }
}

// Sorting is opt-in. Leave the model untouched until pointerup so Escape,
// losing capture or cancelling a touch can discard the preview atomically.
pub struct Move {
    pub from_list: String,
    pub from: usize,
    pub to_list: String,
    pub to: usize,
}

pub struct SortDrag {
    item: Element,
    dialog: Element,
    body: Element,
    pointer: i32,
    origin: (i32,i32),
    ghost: Option<HtmlElement>,
    preview: Option<Element>,
    step: std::rc::Rc<std::cell::Cell<i32>>,
    timer: Option<(i32,wasm_bindgen::closure::Closure<dyn FnMut()>)>,
}

impl Drop for SortDrag {
    fn drop(&mut self) {
        if let Some((timer,_))=&self.timer && let Some(w)=web_sys::window() {w.clear_interval_with_handle(*timer)}
        let _=self.dialog.release_pointer_capture(self.pointer);
        if let Some(ghost)=&self.ghost {ghost.remove()}
        if let Some(el)=&self.preview {let _=el.remove_attribute("data-drop");}
        let _=self.item.remove_attribute("data-dragging");
    }
}

impl SortDrag {
    pub fn start(target:&Element,e:&web_sys::PointerEvent)->Result<Option<Self>> {
        if e.button()!=0 || !e.is_primary() || target.closest("[data-no-drag]")?.is_some() {return Ok(None)}
        let Some(item)=target.closest("[data-sort-item]:not(:disabled)")? else {return Ok(None)};
        if item.query_selector("[data-sort-handle]")?.is_some() && target.closest("[data-sort-handle]")?.is_none() {return Ok(None)}
        let Some(dialog)=item.closest("dialog,[data-sort-host]")? else {return Ok(None)};
        let Some(body)=item.closest(".dialog-body,[data-sort-scroll]")? else {return Ok(None)};
        Ok(Some(Self{item,dialog,body,pointer:e.pointer_id(),origin:(e.client_x(),e.client_y()),
            ghost:None,preview:None,step:Default::default(),timer:None}))
    }

    pub fn matches(&self,e:&web_sys::PointerEvent)->bool {self.pointer==e.pointer_id()}

    fn begin(&mut self)->Result {
        let r=self.item.get_bounding_client_rect();
        let ghost=self.item.clone_node_with_deep(true)?.unchecked_into::<HtmlElement>();
        ghost.remove_attribute("data-sort-item")?;
        ghost.set_attribute("inert","")?;
        ghost.set_attribute("aria-hidden","true")?;
        ghost.set_attribute("style",&format!("position:fixed;pointer-events:none;opacity:.8;z-index:40;margin:0;width:{}px;height:{}px;left:{}px;top:{}px",r.width(),r.height(),r.left(),r.top()))?;
        self.dialog.set_pointer_capture(self.pointer)?;
        self.item.parent_element().ok_or("detached field")?.append_child(&ghost)?;
        self.ghost=Some(ghost);
        self.item.set_attribute("data-dragging","")?;
        let step=self.step.clone();
        let body=self.body.clone();
        let scroll=wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move ||{
            if step.get()!=0 {body.set_scroll_top(body.scroll_top()+step.get())}
        });
        let id=web_sys::window().unwrap().set_interval_with_callback_and_timeout_and_arguments_0(scroll.as_ref().unchecked_ref(),24)?;
        self.timer=Some((id,scroll));
        Ok(())
    }

    pub fn update(&mut self,e:&web_sys::PointerEvent)->Result<Option<Move>> {
        let (x,y)=(e.client_x(),e.client_y());
        let (dx,dy)=(x-self.origin.0,y-self.origin.1);
        if self.ghost.is_none() {
            if e.type_()!="pointermove" || dx*dx+dy*dy<=16 {return Ok(None)}
            self.begin()?;
        }
        e.prevent_default();
        self.ghost.as_ref().unwrap().style().set_property("translate",&format!("{dx}px {dy}px"))?;
        let r=self.body.get_bounding_client_rect();
        self.step.set(if (y as f64)<r.top()+40. {-10} else if (y as f64)>r.bottom()-40. {10} else {0});
        if let Some(old)=self.preview.take(){old.remove_attribute("data-drop")?}
        let doc=self.item.owner_document().ok_or("detached field")?;
        let Some(hit)=doc.element_from_point(x as f32,y as f32) else {return Ok(None)};
        let Some(dest)=hit.closest("[data-sort-list]")? else {return Ok(None)};
        if !self.dialog.contains(Some(&dest)) {return Ok(None)}
        let source=self.item.closest("[data-sort-list]")?.ok_or("missing source")?;
        let from_list=source.get_attribute("data-sort-list").unwrap_or_default();
        let to_list=dest.get_attribute("data-sort-list").unwrap_or_default();
        let from=self.item.get_attribute("data-sort-item").and_then(|v|v.parse().ok()).ok_or("missing index")?;
        let vertical=dest.get_attribute("data-sort-axis").as_deref()==Some("y") || to_list=="labels" || dest.closest(".cn-columns")?.is_some();
        let items=dest.query_selector_all("[data-sort-item]")?;
        let mut to=0;
        for i in 0..items.length() {
            let other=items.item(i).unwrap().unchecked_into::<Element>();
            if other==self.item {continue}
            let b=other.get_bounding_client_rect();
            let before=if vertical {(y as f64)<b.top()+b.height()/2.}
                else {(y as f64)<b.top() || (y as f64)<=b.bottom() && (x as f64)<b.left()+b.width()/2.};
            if before {
                other.set_attribute("data-drop",if vertical {"down"} else {"right"})?;
                self.preview=Some(other);
                break
            }
            to+=1;
        }
        Ok(Some(Move{from_list,from,to_list,to}))
    }
}

pub fn copy(value: String, notice: Element, lang: crate::settings::Language) {
        let Some(doc) = notice.owner_document() else {return};
        wasm_bindgen_futures::spawn_local(async move {
            let Some(window) = doc.default_view() else { return; };
            let clipboard = window.navigator().clipboard();
            if clipboard.is_undefined() || wasm_bindgen_futures::JsFuture::from(clipboard.write_text(&value)).await.is_err() {
                let Ok(el) = doc.create_element("textarea") else { return; };
                let area: web_sys::HtmlTextAreaElement = el.unchecked_into();
                area.set_value(&value);
                if let Some(body) = doc.body() { let _ = body.append_child(&area); }
                area.select();
                let ok = js_sys::Reflect::get(&doc,&"execCommand".into()).ok()
                    .and_then(|v| v.dyn_into::<js_sys::Function>().ok())
                    .and_then(|f| f.call1(&doc,&"copy".into()).ok()).is_some();
                area.remove();
                if !ok { return; }
            }
            notice.set_text_content(Some(lang.text("Copied successfully","复制成功")));
            let Ok(close) = doc.create_element("button") else { return; };
            if notice.id()=="log-notice" {close.set_id("log-dismiss");}
            else {let _ = close.set_attribute("data-op","dismiss-copy");}
            // beta.14 helper/notification.ts uses a 14 px, 1.75 stroke close glyph.
            close.set_inner_html(r#"<svg width="14" height="14" style="pointer-events:none;vertical-align:middle" fill="none" viewBox="0 0 24 24" stroke-width="1.75" stroke="currentColor" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M6 18L18 6M6 6l12 12"/></svg>"#);
            let _ = close.set_attribute("aria-label",lang.text("Close","关闭"));
            let _ = notice.append_child(&close);
            let clear = wasm_bindgen::closure::Closure::once_into_js(move || {
                if notice.contains(Some(&close)) { notice.set_text_content(None); }
            });
            let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(clear.unchecked_ref(),2000);
        });
    }
