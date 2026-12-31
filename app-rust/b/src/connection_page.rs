#[path = "connection_settings.rs"]
mod preferences;
use web_sys::HtmlDialogElement;
use crate::controls::{self, Controls, Action, History};
use web_sys::HtmlSelectElement;
#[path = "connection_controls.rs"]
mod toolbar;
use crate::{browser::Listener, connection_fields::*, icons, logs::words, session::Session, settings::Language, wire::ConnectionRow as Row};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlInputElement, Storage, Event};
type Result<T = ()> = std::result::Result<T, JsValue>;
const KEY: &str = "nodekeep-rust-b/connections-v1";
#[derive(Clone, Default)]
enum SourceFilter {
    #[default]
    All,
    Address(String), // An empty address is Inner.
    Invalid,
}

impl SourceFilter {
    fn decode(value: &str) -> Self {
        match value {
            "all" => Self::All,
            _ => value.strip_prefix("ip:").map_or(Self::Invalid, |ip| Self::Address(ip.into())),
        }
    }
}

// Runtime filters survive navigation and backend changes, but not a reload.
#[derive(Clone, Default)]
pub struct Filters {
    position:Option<(i32,i32)>,
    pub(crate) all: bool,
    search: String,
    source: SourceFilter,
}

#[derive(Default)]
struct State {
    geo:crate::geo::Geo,
    blocked:bool,
    available: Vec<String>,
    active_count: usize,
    pressed: Option<crate::ui::Press>,
    batch_press: Option<(usize,Vec<String>)>,
    geo_failed_on_screen: bool,
    geo_guard: Vec<(Rc<Row>,bool)> ,
    resize: Option<(String, i32, i32)>, card_open: BTreeSet<String>, busy: BTreeSet<String>, range: Option<(usize, usize)>, nodes: std::collections::HashMap<String, (Element, String)>, header: String,
    items: Vec<Item>, offsets: Vec<i32>, targets: Vec<String>, columns: Vec<String>,
    cfg: Options, all: bool, search: String, source: SourceFilter,
    revision: Option<(u64, u64, bool)>, card: bool, rows: Vec<(Rc<Row>, bool)>, backend: String,
}

pub struct Page {
    proxy: RefCell<Option<Rc<crate::proxy_page::Page>>>,
    root: Element, session: Rc<RefCell<Session>>, lang: Language, storage: Option<Storage>,
    drag: RefCell<Option<controls::SortDrag>>,
    controls: RefCell<Controls>, history: History,
    state: RefCell<State>, listeners: RefCell<Vec<Listener>>,
}

fn selected(b: bool) -> &'static str {if b {" selected"} else {""}}

fn checked(b: bool) -> &'static str {if b {" checked"} else {""}}

fn option(k: &str, v: &str, c: bool) -> String {format!(r#"<option value="{}"{}>{}</option>"#, escape(k), selected(c), escape(v))}

fn button(id: &str, name: &str, icon: &str) -> String {format!(r#"<button type="button" data-op="{id}" aria-label="{name}" title="{name}">{icon}</button>"#)}

impl State {
    fn geo_enabled(&self,card:bool)->bool{
        if card{self.cfg.card_group=="geo"||self.cfg.lines.iter().flatten().any(|k|k=="geo")}
        else{self.cfg.columns.iter().any(|k|k=="geo")}
    }
    fn filtered(&self)->bool{
        !self.search.trim().is_empty()||self.cfg.quick&&!self.cfg.exclude.trim().is_empty()
    }
    fn close_snapshot(&self)->(usize,Vec<String>){
        (self.active_count,self.targets.clone())
    }
    fn geo_changed(&self,session:&Session,lang:Language)->bool{
        if self.geo_guard.is_empty(){return false}
        let data=session.data.connections.published();
        let display=Display{geo:&self.geo,cfg:&self.cfg,card:self.card,backend:&self.backend,lang};
        let search=words(&self.search,"i");
        let exclude=if self.cfg.quick{words(&self.cfg.exclude,"i")}else{vec![]};
        self.geo_guard.iter().any(|(row,hit)|{
            let Some(now)=data.active.get(&row.id)else{return false};
            if now.created_at!=row.created_at{return false}
            // A failed lookup displayed an empty value. A retry can replace
            // it while the pointer is down, even for an unchanged address.
            if now.destination==row.destination&&!self.geo_failed_on_screen{return false}
            let ip=address(&now.destination).0;
            if !self.geo.resolved(ip){return true}
            let geo=self.geo.value(ip);
            *hit!=matches_filters(&display,row,false,true,&search,&exclude,Some(&geo))
        })
    }
}
fn matches_filters(display:&Display,row:&Row,closed:bool,enabled:bool,search:&[js_sys::RegExp],exclude:&[js_sys::RegExp],geo:Option<&str>)->bool{
    let cfg=display.cfg;
    let matches=|words:&[js_sys::RegExp],all:bool|words.iter().all(|re|KEYS[1..].iter().any(|k|{
        if *k=="geo"&&!enabled{return false}
        if !all&&!(if display.card{cfg.lines.iter().flatten().any(|v|v==k)}else{cfg.columns.iter().any(|v|v==k)}){return false}
        if *k=="geo"&&let Some(value)=geo{return re.test(value)}
        re.test(&display.value(row,closed,k))
    }));
    (exclude.is_empty()||!matches(exclude,true))&&matches(search,cfg.hidden)
}

impl Page {

    pub fn mount(doc: &Document, session: Rc<RefCell<Session>>, lang: Language, storage: Option<Storage>) -> Result<Rc<Self>> {
        let root = doc.get_element_by_id("connections").ok_or(JsValue::NULL)?;
        let mut cfg: Options = storage.as_ref().and_then(|s|crate::migration::read(s,KEY)).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
        if matches!(cfg.sort.as_str(),"geo"|"geoip"){cfg.sort="host".into()}
        cfg.migrate_labels();
        let Filters {all, search, source,..} = session.borrow().connection_filters.clone();
        let page = Rc::new(Self {proxy:Default::default(),root, session, lang, storage, drag: Default::default(), controls: Default::default(), history: Default::default(), state: RefCell::new(State {cfg, all, search, source, ..Default::default()}), listeners: RefCell::new(vec![])});
        let t = |a, b|lang.text(a, b);
        page.root.set_attribute("data-control-host", "")?;
        page.root.set_inner_html(&format!(r#"<div class="cn-tools"><div class="cn-tabs"><button data-op="active"></button><button id="cn-tab-all" data-op="all" aria-haspopup="listbox"></button><select id="cn-closed" data-field="closed" hidden></select></div>
 <div id="cn-order"><select id="cn-sort" data-field="sort"></select><button id="cn-direction" data-op="direction"></button></div><select id="cn-source" data-field="source"></select><div id="cn-search-box">{}<input class="ui-input" id="cn-search" type="text" role="combobox" aria-haspopup="listbox" aria-expanded="false" autocomplete="off" placeholder="{}">{}</div>
 <button id="cn-geo-retry" hidden data-op="geo-retry" title="{retry}" aria-label="{retry}">{}<span>{retry}</span></button><div class="cn-actions"><button id="cn-groups" data-op="toggle-groups" hidden></button>{}{}{}{}</div></div>
 <div id="cn-settings"></div><div id="cn-notice" class="ui-notice" role="status"></div>
 <div id="cn-scroll"><div id="cn-list"></div></div><div id="cn-detail"></div>"#,
        button("scope", t("Search displayed columns", "仅搜索展示的列"), icons::FUNNEL),
        t("Search | Regex", "搜索 | Regex"), button("clear", t("Clear", "清空"), icons::X_MARK), icons::ARROW_PATH,
        button("settings", t("Settings", "设置"), icons::WRENCH_SCREWDRIVER), button("quick", t("Quick filter", "快速过滤"), icons::LINK), button("pause", t("Pause", "暂停"), icons::PAUSE), button("batch", t("Close connections", "断开连接"), icons::X_MARK), retry=t("Retry GeoIP", "重试归属查询")));
        page.find("#cn-search")?.unchecked_ref::<HtmlInputElement>().set_value(&page.state.borrow().search);
        for name in ["pointermove","mouseover","mouseout","focusin","touchstart","touchmove","touchend","touchcancel","mousedown","focusout","compositionstart","compositionend","pointerdown", "click", "input", "change", "contextmenu", "keydown"]{
            let weak = Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(&page.root, name, move|e|{if let Some(p) = weak.upgrade() {// Consume the frozen target before publishing changes skipped during a press.
                let finish=e.type_()=="click" && p.state.borrow().pressed.is_some();
                let _ = p.event(e);
                if finish {
                    let pending={
                        let s=p.state.borrow();
                        let session=p.session.borrow();
                        s.pressed.is_none() && (s.geo.dirty() || s.geo_failed_on_screen!=s.geo.failed ||
                            (!session.data.connections.paused() && s.revision.is_none_or(|r|r.1!=session.data.revisions[2])))
                    };
                    if pending{let _=p.refresh();}
                }}})?);
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&page.find("#cn-scroll")?.into(), "scroll", move |_|{
            if let Some(p) = weak.upgrade() && let Ok(mut s) = p.state.try_borrow_mut() {let _ = p.paint(&mut s);}
        })?);
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&web_sys::window().unwrap(), "resize", move |_|{
            if let Some(p) = weak.upgrade() {let _ = p.controls.borrow().reposition();
                p.state.borrow_mut().revision = None;
                let _ = p.refresh();}
        })?);
        for name in ["pointerdown", "pointermove", "pointerup", "pointercancel", "dblclick"]{
            let weak = Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(doc, name, move|e|{
                if let Some(p) = weak.upgrade() {
                    if let Some(pointer)=e.dyn_ref::<web_sys::PointerEvent>() {let _=p.sort_event(pointer);}
                    if name == "pointerup" {p.release(&e)}
                    if name == "pointercancel" && let Some(pointer) = e.dyn_ref::<web_sys::PointerEvent>() {
                        let matched=p.state.borrow().pressed.as_ref().is_some_and(|v|v.id==pointer.pointer_id());
                        if matched {p.cancel_press()}
                    }
                    let _ = p.resize(e);
                }
            })?);
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(doc, "contextmenu", move |_| {
            if let Some(p) = weak.upgrade() {p.cancel_press()}
        })?);
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&web_sys::window().unwrap(), "blur", move |_| {
            if let Some(p) = weak.upgrade() {p.drag.borrow_mut().take(); p.cancel_press();}
        })?);
        page.mount_controls(doc)?;
        page.mount_settings()?;
        let position=page.session.borrow_mut().connection_filters.position.take();
        if let Some((left,top))=position{
            page.refresh()?;
            let area=page.find("#cn-scroll")?;
            area.set_scroll_top(top);area.set_scroll_left(left);
        }
        Ok(page)
    }

    fn find(&self, sel: &str) -> Result<Element> {self.root.query_selector(sel)?.ok_or(JsValue::NULL)}

    fn save(&self, s: &State) {
        crate::save_notice::save_or_notify(
            || match (&self.storage, serde_json::to_string(&s.cfg)) {
                (Some(store), Ok(json)) => crate::migration::write(store, KEY, &json),
                _ => Err(()),
            },
            || crate::ui::save_failed(),
        );
    }

    pub(crate) fn cancel_press(&self) {
        let pending = {let mut s=self.state.borrow_mut();s.batch_press=None;s.pressed.take()};
        if pending.is_some() {let _ = self.refresh();}
    }

    // A pointerup precedes click. Keep the DOM and its request snapshot intact
    // through click dispatch, including when the connection stream has advanced.
    fn release(self: &Rc<Self>, e: &Event) {
        let Some(pointer) = e.dyn_ref::<web_sys::PointerEvent>() else {return};
        let id = pointer.pointer_id();
        let Some(start)=self.state.borrow().pressed.as_ref().filter(|v|v.id==id).map(|v|v.started) else{return};
        let weak = Rc::downgrade(self);
        let release = wasm_bindgen::closure::Closure::once_into_js(move || {
            if let Some(p) = weak.upgrade() {
                let pending=p.state.borrow().pressed.as_ref().is_some_and(|v|v.id==id && v.started==start);
                if pending {p.cancel_press();}
            }
        });
        let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(release.unchecked_ref(), crate::ui::CLICK_FALLBACK_MS);
    }

    fn resize(&self, e: Event) -> Result {
        let Some(mouse) = e.dyn_ref::<web_sys::MouseEvent>()else {return Ok(())};
        let mut s = self.state.borrow_mut();
        match e.type_().as_str() {
            "pointerdown"|"dblclick" => {
                let Some(key) = e.target().and_then(|n|n.dyn_into::<Element>().ok()).and_then(|n|n.get_attribute("data-resize"))else {return Ok(())};
                e.prevent_default();
                if e.type_() == "dblclick" {s.cfg.widths.remove(&key);} else {
                    s.resize = Some((key.clone(), mouse.client_x(), width(&s.cfg, &key)));
                    return Ok(())
                }
            },
            "pointermove" => {
                let Some((key, x, w)) = s.resize.clone()else {return Ok(())};
                s.cfg.widths.insert(key, (w+mouse.client_x()-x).clamp(40, 1400));
            },
            _ => {if s.resize.take().is_none() {return Ok(())}}
        }
        if e.type_() != "pointermove" {self.save(&s)}
        s.range = None;
        self.paint(&mut s)
    }

    fn event(self: &Rc<Self>, e: Event) -> Result {
        let Some(target) = e.target().and_then(|v|v.dyn_into::<Element>().ok()) else {return Ok(())};
        if target.closest("#cn-proxies")?.is_some(){return Ok(())}
        if target.closest("#cn-labels")?.is_some(){self.control_event(&target,&e)?;return Ok(())}
        if e.type_()=="click" {
            let mut s=self.state.borrow_mut();
            let press=s.pressed.take();
            let batch=s.batch_press.take();
            if press.is_some() || target.closest(".cn-row,[data-op=batch],.cn-group")?.is_some(){
                if !crate::ui::Press::accepts(press.as_ref(),&target,&e,&self.session.borrow())?
                    || batch.is_some_and(|old|old!=s.close_snapshot()||s.geo_changed(&self.session.borrow(),self.lang)){
                    e.prevent_default();
                    return Ok(())
                }
            }
        }
        if e.type_()=="keydown" && e.unchecked_ref::<web_sys::KeyboardEvent>().key()=="Escape" && self.drag.borrow_mut().take().is_some() {
            e.prevent_default();
            return Ok(())
        }
        if e.type_()=="pointerdown" {
            *self.drag.borrow_mut()=controls::SortDrag::start(&target,e.unchecked_ref())?;
        }
        if e.type_()=="click" && target.closest("[data-op=settings]")?.is_some() {
            self.settings_dialog()?;
        }
        if self.control_event(&target, &e)? {return Ok(())}
        if !matches!(e.type_().as_str(),"click"|"pointerdown"|"contextmenu"|"change"|"input") {return Ok(())}
        let Ok(mut s) = self.state.try_borrow_mut() else {return Ok(())};
        if e.type_() == "pointerdown" {
            if let Some(pointer) = e.dyn_ref::<web_sys::PointerEvent>()
                && pointer.is_primary() && pointer.button() == 0 && !pointer.ctrl_key()
                && target.closest(".cn-row,[data-op=batch],.cn-group")?.is_some() {
                s.pressed=Some(crate::ui::Press::start(&target,pointer,&self.session.borrow())?);
                s.batch_press=target.closest("[data-op=batch]")?.map(|_|s.close_snapshot());
            }
            // Keep focus in the input so clearing cannot commit a history entry.
            if target.closest("[data-op=clear]")?.is_some() {e.prevent_default()}
            return Ok(())
        }
        if e.type_() == "contextmenu" {
            if let Some(cell) = target.closest("td[data-col]")?{e.prevent_default();
                let value=cell.get_attribute("title").unwrap_or_default();
                if !value.is_empty() && value!="-" {controls::copy(value,self.find("#cn-notice")?,self.lang)}}
            return Ok(())
        }
        if target.id() == "cn-search" {
            let value = target.unchecked_ref::<HtmlInputElement>().value();
            if e.type_() != "input" {return Ok(())}
            self.history.pending(true);
            self.controls.borrow_mut().dismiss();
            s.search = value;
        } else if e.type_()=="change" || (e.type_()=="input" && target.id()=="cn-exclude") {
            let Some(key) = target.get_attribute("data-field")else {return Ok(())};
            let input = target.dyn_ref::<HtmlInputElement>();
            let on = input.is_some_and(|i|i.checked());
            let value = js_sys::Reflect::get(&target, &"value".into())?.as_string().unwrap_or_default();
            match key.as_str() {
                "full" => s.cfg.full = on,
                "quick" => s.cfg.quick = on,
                "closed" => s.cfg.closed_only = value != "all",
                "exclude" => s.cfg.exclude = value,
                "source" => s.source = SourceFilter::decode(&value),
                "sort" => {
                    s.cfg.desc = numeric(&value) || value=="time";
                    s.cfg.sort = value;
                }
                "cardGroup" => {
                    s.cfg.card_group = value;
                    s.card_open.clear();
                }
                _ => return Ok(())
            }
        } else if e.type_() == "click" {
            let Some(node) = target.closest("[data-op]")? else {return Ok(())};
            let op = node.get_attribute("data-op").unwrap_or_default();
            match op.as_str() {
                "dismiss-copy" => {self.find("#cn-notice")?.set_text_content(None); return Ok(())},
                "clear" => {
                    let input = self.find("#cn-search")?.unchecked_into::<HtmlInputElement>();
                    input.set_value("");
                    s.search.clear();
                    self.history.pending(false);
                    self.controls.borrow_mut().dismiss();
                },
                "scope" => s.cfg.hidden = !s.cfg.hidden,
                "toggle-groups" => {
                    if s.card_open.is_empty() {s.card_open = s.items.iter().filter_map(|v|if let Item::Group(key, _, _) = v {Some(key.clone())} else {None}).collect()} else {s.card_open.clear()}
                },
                "direction" => s.cfg.desc = !s.cfg.desc,
                "active" => s.all = false,
                "all" => s.all = true,
                "geo-retry"=>{s.geo=Default::default();s.revision=None;drop(s);return self.refresh()},
                "pause" => self.session.borrow_mut().data.connections.toggle(),
                "quick" => s.cfg.quick = !s.cfg.quick,
                "more" => {
                    drop(s);
                    self.dialog("cn-dialog")?.close();
                    let scroll=self.find("#cn-scroll")?;
                    self.session.borrow_mut().connection_filters.position=Some((scroll.scroll_left(),scroll.scroll_top()));
                    return web_sys::window().unwrap().location().set_hash("/settings?section=connectionSettings")
                }
                "add-field"|"remove-field"|"add-line"|"remove-line"|"preset" => {
                    self.edit_fields(&mut s,&op,&node)?;
                }
                _ => {drop(s);
                    return self.action(&op, node, e)}
            }
        } else {return Ok(())}
        self.apply_filters(s)
    }

    fn apply_filters(&self, mut s: std::cell::RefMut<'_, State>) -> Result {
        s.revision = None;
        self.session.borrow_mut().connection_filters = Filters {
            position:None, all: s.all, search: s.search.clone(), source: s.source.clone(),
        };
        self.save(&s);
        drop(s);
        self.find("#cn-scroll")?.set_scroll_top(0);
        self.refresh()
    }

    fn place_slider(&self) -> Result {
        let Some(active)=self.root.query_selector(".cn-tools [aria-pressed=true][data-op=active],.cn-tools [aria-pressed=true][data-op=all]")? else {return Ok(())};
        let tabs=self.find(".cn-tools .cn-tabs")?;
        let active=active.unchecked_ref::<web_sys::HtmlElement>();
        let (left,width)=(active.offset_left(),active.offset_width());
        tabs.set_attribute("style",&format!("--tab-left:{left}px;--tab-width:{width}px"))
    }

    fn icon_button(&self, op: &str, label: &str, svg: &str) -> Result<Element> {
        let el = self.find(&format!("[data-op={op}]"))?;
        el.set_attribute("data-tip", label)?;
        el.remove_attribute("title")?;
        if el.get_attribute("aria-label").as_deref() != Some(label) {
            el.set_attribute("aria-label", label)?;
            if let Some(tip) = el.next_element_sibling().filter(|n|n.id()=="ui-tip") {tip.set_text_content(Some(label))}
            el.set_inner_html(svg);
        }
        Ok(el)
    }

    pub fn sync_settings(&self)->Result {
        if let Some(raw)=self.storage.as_ref().and_then(|s|crate::migration::read(s,KEY))
            &&let Ok(mut cfg)=serde_json::from_str::<Options>(&raw){
            if matches!(cfg.sort.as_str(),"geo"|"geoip"){cfg.sort="host".into()}
            cfg.migrate_labels();
            let mut s=self.state.borrow_mut();s.cfg=cfg;s.revision=None;
        }
        self.refresh()
    }
    pub fn refresh(&self) -> Result {
        let session = self.session.borrow();
        let c = &session.data.connections;
        let mut s = self.state.borrow_mut();
        let card = s.cfg.mode == "card" || (s.cfg.mode == "auto" && web_sys::window().unwrap().inner_width()?.as_f64().unwrap_or(1024.)<=768.);
        let rev = (session.generation, if c.paused() {u64::MAX} else {session.data.revisions[2]}, card);
        if s.revision.is_some_and(|r|r.0 != session.generation) {self.proxy.take();self.find("#cn-detail")?.set_text_content(None);
            s.busy.clear();}
        if self.proxy.borrow().is_some(){
            if self.find("#cn-detail dialog[open]").is_err(){self.proxy.take();}
            else if self.find("#cn-proxies:not([hidden])").is_ok() && let Some(p)=self.proxy.borrow().as_ref(){p.refresh(false)?;}
        }
        let batch = self.find("[data-op=batch]")?;
        if s.blocked || s.busy.contains("") || session.phase != crate::session::Phase::Online || s.all && s.cfg.closed_only {batch.set_attribute("disabled", "")?} else {batch.remove_attribute("disabled")?}
        if s.pressed.is_some() && s.revision.is_some_and(|r|r.0 == session.generation) {
            if s.batch_press.is_some()&&!s.geo_guard.is_empty()&&(s.revision!=Some(rev)||s.geo.dirty()){
                s.geo.sync(true,session.generation,self.lang,c.published());
            }
            return Ok(())
        }
        if s.revision==Some(rev)&&!s.geo.dirty()&&s.geo_failed_on_screen==s.geo.failed{return Ok(())}
        let enabled=s.geo_enabled(card);
        s.geo.sync(enabled,session.generation,self.lang,c.published());
        s.blocked=s.geo.loading&&s.filtered();
        let label=if s.blocked{self.lang.text("Loading GeoIP information","归属信息加载中")}else{self.lang.text("Close connections","断开连接")};
        batch.set_attribute("title",label)?;
        batch.set_attribute("aria-label",label)?;
        batch.toggle_attribute_with_force("disabled",s.blocked||s.busy.contains("")||session.phase!=crate::session::Phase::Online||s.all&&s.cfg.closed_only)?;
        self.find("#cn-geo-retry")?.toggle_attribute_with_force("hidden",!s.geo.retryable())?;
        let backend = session.profile.as_ref().map(|b|b.id.as_str()).unwrap_or("");
        if s.backend != backend {
            s.card_open.clear();
            s.backend = backend.into();
            for id in ["cn-dialog","cn-labels"] {self.dialog(id)?.close()}
            self.proxy.take();self.find("#cn-detail")?.set_text_content(None);}
        s.card = card;
        s.revision = Some(rev);
        let data = c.published();
        s.active_count = data.active.len();
        let cfg = &s.cfg;
        let display = Display {geo:&s.geo,cfg, card, backend, lang: self.lang};
        let source = self.source_choices(&s, data)?;
        let search = words(&s.search, "i");
        let exclude = if cfg.quick {words(&cfg.exclude, "i")} else {vec![]};
        let mut guard=Vec::new();
        let track=enabled&&s.filtered();
        let scroll = self.find("#cn-scroll")?;
        let top = scroll.scroll_top();
        let anchor = if top>0 && s.revision.is_some() {
            let index = s.offsets.partition_point(|v|*v<=top).saturating_sub(1);
            match s.items.get(index) {Some(Item::Row(i)) => Some((s.rows[*i].0.id.clone(), top-s.offsets[index])), _ => None}
        } else {None};
        let mut rows = vec![];
        let mut counts = [0, 0];
        for (closed, items) in [(false, data.active.values().collect::<Vec<_>>()), (true, data.closed.iter().collect())]{
            for r in items {
                if matches!(s.source, SourceFilter::Invalid) || source.as_ref().is_some_and(|label|*label != cfg.label(address(&r.source).0, backend)) {continue}
                let hit=matches_filters(&display,r,closed,enabled,&search,&exclude,None);
                if track&&!closed{guard.push((r.clone(),hit))}
                if !hit {continue}
                counts[closed as usize] += 1;
                if if closed {s.all} else {!s.all || !cfg.closed_only}{rows.push((r.clone(), closed))}
            }}
        let t = |a, b|self.lang.text(a, b);
        let count = |n: usize, total: usize|if n == total {n.to_string()} else {format!("{n} / {total}")};
        for (key, label, n, active) in [("active", t("Active", "活跃"), count(counts[0], data.active.len()), !s.all), ("all", if cfg.closed_only {t("Closed", "已关闭")} else {t("All", "全部")}, if cfg.closed_only {count(counts[1], data.closed.len())} else {count(counts[0]+counts[1], data.active.len()+data.closed.len())}, s.all)]{
            let el = self.find(&format!("[data-op={key}]"))?;
            let text = if active {format!("{label}<span>{n}</span>{}", if key == "all" {icons::CHEVRON_DOWN} else {""})} else {label.into()};
            el.set_inner_html(&text);
            el.set_attribute("aria-pressed", if active {"true"} else {"false"})?;
        }
        self.root.set_attribute("data-layout", if card {"card"} else {"table"})?;
        let tab = self.find("#cn-tab-all")?;
        self.place_slider()?;
        if s.all {tab.set_attribute("data-select", "cn-closed")?} else {tab.remove_attribute("data-select")?}
        self.select("cn-closed")?.set_value(if cfg.closed_only {"closed"} else {"all"});
        self.find("#cn-groups")?.toggle_attribute_with_force("hidden", !card || !groupable(&cfg.card_group))?;
        if card {
            let select = self.select("cn-sort")?;
            select.set_value(&cfg.sort);
            controls::sync(&select)?;
            let direction = match (cfg.sort.as_str(), cfg.desc) {
                ("time", true) => t("Newest first", "最新在前"),
                ("time", false) => t("Oldest first", "最早在前"),
                (k, true) if numeric(k) => t("Largest first", "从大到小"),
                (k, false) if numeric(k) => t("Smallest first", "从小到大"),
                (_, true) => "Z → A",
                (_, false) => "A → Z",
            };
            self.icon_button("direction", direction, if cfg.desc {icons::BARS_ARROW_DOWN} else {icons::BARS_ARROW_UP})?;
            if groupable(&cfg.card_group) {
                let open = !s.card_open.is_empty();
                let toggle = self.icon_button("toggle-groups",
                    if open {t("Collapse all groups", "折叠全部分组")} else {t("Expand all groups", "展开全部分组")},
                    if open {icons::CHEVRON_UP} else {icons::CHEVRON_DOWN})?;
                if rows.is_empty() {toggle.set_attribute("disabled", "")?} else {toggle.remove_attribute("disabled")?}
            }
        }
        let scope = self.icon_button("scope", if cfg.hidden {t("Search hidden columns too", "搜索包含隐藏的列")} else {t("Search displayed columns", "仅搜索展示的列")}, icons::FUNNEL)?;
        scope.set_attribute("aria-pressed", if cfg.hidden {"true"} else {"false"})?;
        let quick = self.icon_button("quick", if cfg.quick {t("Show connection", "显示连接")} else {t("Hide connection", "隐藏连接")},
            if cfg.quick {icons::LINK_SLASH} else {icons::LINK})?;
        quick.set_attribute("aria-pressed", if cfg.quick {"true"} else {"false"})?;
        let pause = self.find("[data-op=pause]")?;
        pause.set_inner_html(if c.paused() {icons::PLAY} else {icons::PAUSE});
        let label = if c.paused() {t("Resume", "恢复")} else {t("Pause", "暂停")};
        pause.set_attribute("title", label)?;
        pause.set_attribute("aria-label", label)?;
        s.geo_failed_on_screen=s.geo.failed;
        s.geo_guard=guard;
        s.rows = rows;
        self.controls.borrow().reposition()?;
        self.render(&mut s)?;
        if let Some((id, dy)) = anchor && let Some(at) = s.items.iter().position(|item|matches!(item, Item::Row(i) if s.rows[*i].0.id == id)) {
            let y = s.offsets[at]+dy;
            if top != y {scroll.set_scroll_top(y);
                self.paint(&mut s)?}
        }
        Ok(())
    }

    fn disconnect(self: &Rc<Self>, node: &Element, batch: bool) -> Result {
        let session = self.session.borrow();
        if !session.wanted || session.phase != crate::session::Phase::Online {return Ok(())}
        let Some(backend) = session.profile.as_ref()else {return Ok(())};
        let mut s = self.state.borrow_mut();
        let generation = session.generation;
        if s.revision.map(|r|r.0) != Some(generation) || s.backend != backend.id {return Ok(())}
        // Rows stay frozen through click. Never substitute the live order or
        // promote a partial selection to CloseAll after a stream update.
        let reused=|row:&Row|session.data.connections.live.active.get(&row.id)
            .is_some_and(|v|v.created_at!=row.created_at);
        let targets = if batch {
            if s.blocked || s.all && s.cfg.closed_only || s.targets.is_empty() {return Ok(())}
            // A just-arrived row can fall outside the filter even if every
            // displayed row matched when pressed. CloseAll would include it.
            if s.targets.len()==s.active_count && !s.filtered() && matches!(s.source, SourceFilter::All) {
                if !session.data.connections.paused()&&s.rows.iter().any(|(r,c)|!*c&&reused(r)){return Ok(())}
                vec![None]
            } else {
                s.rows.iter().filter(|(r,c)|!*c&&!reused(r))
                    .map(|(r,_)|Some((r.id.clone(),r.created_at))).collect()
            }
        } else {
            let Some(id) = node.closest("[data-id]")?.and_then(|el|el.get_attribute("data-id"))else {return Ok(())};
            if id.is_empty() || !s.targets.contains(&id) {return Ok(())}
            let Some((r,_))=s.rows.iter().find(|(r,c)|!*c&&r.id==id&&!reused(r))else{return Ok(())};
            vec![Some((id,r.created_at))]
        };
        let token = if batch {String::new()} else {targets[0].as_ref().unwrap().0.clone()};
        if !s.busy.insert(token.clone()) {return Ok(())}
        node.set_attribute("disabled", "")?;
        let window = web_sys::window().unwrap();
        let calls = js_sys::Array::new();
        let mut failed = false;
        for target in targets {
            match session.close_row(&window,target.as_ref().map(|(id,start)|(id.as_str(),*start))) {
                Ok(call) => {calls.push(&call);}, Err(_) => failed = true
            }
        }
        let done = js_sys::Promise::all_settled(&calls);
        // A route change drops the page. Only a session change invalidates the result.
        let owner = Rc::downgrade(&self.session);
        let lang = self.lang;
        let weak = Rc::downgrade(self);
        let node = node.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = wasm_bindgen_futures::JsFuture::from(done).await;
            failed|=match result {
                Ok(items) => js_sys::Array::from(&items).iter().any(|v|js_sys::Reflect::get(&v, &"status".into()).ok().and_then(|v|v.as_string()).as_deref() != Some("fulfilled")),
                Err(_) => true
            };
            if !owner.upgrade().is_some_and(|s| s.borrow().generation == generation) { return; }
            if let Some(p) = weak.upgrade() {
                p.state.borrow_mut().busy.remove(&token);
                let _ = node.remove_attribute("disabled");
            }
            if failed {
                crate::ui::notice("close",lang.text("Some connections could not be closed", "部分连接未能断开"),"failure");
            }
        });
        Ok(())
    }

    fn action(self: &Rc<Self>, op: &str, node: Element, e: Event) -> Result {
        if matches!(op, "close"|"batch") {e.stop_propagation();
            return self.disconnect(&node, op == "batch")}
        let mut s = self.state.borrow_mut();
        let key = node.get_attribute("data-key").unwrap_or_default();
        match op {
            "detail" => {
                let id = node.get_attribute("data-id").unwrap_or_default();
                let Some((row, closed)) = s.rows.iter().find(|(r, _)|r.id == id)else {return Ok(())};
                let session = self.session.borrow();
                if s.revision.map(|r|r.0) != Some(session.generation)||session.data.connections.live.active.get(&id).is_some_and(|v|v.created_at!=row.created_at) {return Ok(())}
                let display = Display {geo:&s.geo,cfg: &s.cfg, backend: &s.backend, lang: self.lang, card: false};
                let panel = self.find("#cn-detail")?;
                let _ = node.set_attribute("tabindex", "-1");
                let _ = node.unchecked_ref::<web_sys::HtmlElement>().focus();
                panel.set_inner_html(&crate::connection_detail::content(row, *closed, &display));
                self.proxy.take();
                if let Some(start)=row.chain_list.last(){
                    let p=crate::proxy_page::Page::attach(self.find("#cn-proxies")?,self.session.clone(),self.lang,true)?;
                    p.path(start.clone());
                    self.proxy.replace(Some(p));
                }
                let dialog = self.find("#cn-detail dialog")?.dyn_into::<web_sys::HtmlDialogElement>()?;
                dialog.show_modal()?;
                crate::connection_detail::lookup(self.find("#cn-geo")?, self.storage.as_ref(), &display.value(row, *closed, "destination"), self.lang);
                return Ok(())
            },
            "dismiss" => {self.find("#cn-detail dialog")?.unchecked_ref::<web_sys::HtmlDialogElement>().close();
                return Ok(())},
            "raw"|"overview"|"proxies" => {
                for key in ["raw","overview","proxies"] {
                    if let Ok(tab)=self.find(&format!("#cn-detail [data-op={key}]")){
                        tab.set_attribute("aria-selected",if key==op {"true"} else {"false"})?;
                        self.find(&format!("#cn-{key}"))?.toggle_attribute_with_force("hidden",key!=op)?;
                    }
                }
                if op=="proxies" && let Some(p)=self.proxy.borrow().as_ref(){p.refresh(true)?;p.scroll_selected()?;}
                return Ok(())
            },
            "labels" => {
                drop(s);
                crate::browser::open_labels(&key)?;
                return Ok(())
            }
            "group-column" => {if s.cfg.groups.contains(&key) {s.cfg.groups.retain(|v|v != &key)} else {s.cfg.groups.push(key)}s.cfg.expanded.clear();},
            "pin-column" => {if s.cfg.pinned.get(&key).is_some_and(|v|v == "left") {s.cfg.pinned.remove(&key);} else {s.cfg.pinned.retain(|_,side|side!="left");s.cfg.pinned.insert(key, "left".into());}},
            "sort" if key != "close" => crate::sorting::toggle(&mut s.cfg.sorts, &key, e.unchecked_ref::<web_sys::MouseEvent>().shift_key(), numeric(&key)),
            "group" => {let open = if s.card {&mut s.card_open} else {&mut s.cfg.expanded};
                if !open.remove(&key) {open.insert(key);}},
            _ => return Ok(())
        }
        s.revision = None;
        self.save(&s);
        drop(s);
        self.refresh()?;
        Ok(())
    }

    fn render(&self, s: &mut State) -> Result {
        let c = &s.cfg;
        let d = Display {geo:&s.geo,cfg: c, card: s.card, backend: &s.backend, lang: self.lang};
        let sort = if s.card {&c.sort} else {"host"};
        let locales = js_sys::Array::new();
        let opts = js_sys::Object::new();
        let collator = js_sys::Intl::Collator::new(&locales, &opts).compare();
        let cmp = |x: &str, y: &str|collator.call2(&JsValue::UNDEFINED, &x.into(), &y.into()).ok().and_then(|v|v.as_f64()).map(|v|v.total_cmp(&0.)).unwrap_or_else( || x.cmp(y));
        // Header-only natural order must not affect the base disconnect order.
        js_sys::Reflect::set(&opts, &"numeric".into(), &JsValue::TRUE)?;
        let natural = js_sys::Intl::Collator::new(&locales, &opts).compare();
        let natural_order = s.rows.len() > 10;
        let compare = |a: &(Rc<Row>, bool), b: &(Rc<Row>, bool), k: &str|{
            let num = |x: &(Rc<Row>, bool)|match k {"dl"|"ul" => x.0.speed(k == "dl", x.1), "download" => x.0.downlink_total, "upload" => x.0.uplink_total, _ => start(&x.0)};
            if numeric(k) || k == "time" {return num(a).cmp(&num(b))}
            let x = d.value(&a.0, a.1, k);
            let y = d.value(&b.0, b.1, k);
            if natural_order && matches!(k, "source"|"port") {
                return natural.call2(&JsValue::UNDEFINED, &x.into(), &y.into()).ok()
                    .and_then(|v|v.as_f64()).map_or(std::cmp::Ordering::Equal, |v|v.total_cmp(&0.));
            }
            cmp(&x, &y)
        };
        let primary = s.rows.iter().map(|(r, closed)|{
            let value = match sort {
                "source" => address(&r.source).0.into(),
                "chains" if !r.chain_list.is_empty() => if c.reverse {r.chain_list.concat()} else {r.chain_list.iter().rev().map(String::as_str).collect()},
                _ => d.value(r, *closed, sort),
            };
            (r.id.clone(), value)
        }).collect::<std::collections::BTreeMap<_, _>>();
        s.rows.sort_by(|a, b|{
            let ord = if numeric(sort) || sort == "time" {compare(a, b, sort)} else {cmp(&primary[&a.0.id], &primary[&b.0.id])};
            let ord = ord.then_with( || cmp(&a.0.id, &b.0.id));
            if s.card && c.desc {ord.reverse()} else {ord}
        });
        // Batch requests follow the base order, independent of header sorting and folds.
        s.targets = s.rows.iter().filter(|(_, closed)|!*closed).map(|(r, _)|r.id.clone()).collect();
        if !s.card && !c.sorts.is_empty() {s.rows.sort_by(|a, b|{
                for key in &c.sorts {
                    if !KEYS[1..].contains(&key.id.as_str()) {continue}
                    let o = compare(a, b, &key.id);
                    if !o.is_eq() {return if key.desc != (key.id == "time") {o.reverse()} else {o}}
                }std::cmp::Ordering::Equal
            });}
        s.columns = c.columns.iter().filter(|v|!(s.all && c.closed_only && v.as_str()=="close") && KEYS.contains(&v.as_str())).cloned().collect();
        if s.columns.is_empty() {s.columns.push("host".into())}
        s.columns.sort_by_key(|k|match c.pinned.get(k).map(String::as_str) {Some("left") => 0, Some("right") => 2, _ => 1});
        let groups = if s.card {if groupable(&c.card_group) {vec![c.card_group.clone()]} else {vec![]}} else {c.groups.iter().filter(|k|groupable(k)).take(KEYS.len()).cloned().collect()};
        if !s.card {
            s.columns.sort_by_key(|k|groups.iter().position(|group|group==k).unwrap_or(usize::MAX));
        }
        s.items.clear();
        group(&mut s.items, &s.rows, &d, if s.card {&s.card_open} else {&s.cfg.expanded}, (0..s.rows.len()).collect(), &groups, "");
        let mut y = 0;
        s.offsets.clear();
        for item in &s.items {s.offsets.push(y);
            y += if s.card && matches!(item, Item::Group(..)) {60} else if s.card {20+24*c.lines.iter().filter(|line|!line.is_empty()).count().max(1) as i32} else if c.small {36} else {40};}
        s.offsets.push(y);
        s.range = None;
        self.paint(s)
    }

    fn paint(&self, s: &mut State) -> Result {
        let scroll = self.find("#cn-scroll")?;
        let top = scroll.scroll_top().max(0);
        let bottom = top+scroll.client_height();
        // Read the viewport once. The offsets already include the eight pixel card gutter.
        let first = s.offsets.partition_point(|&v|v<=top).saturating_sub(9);
        let end = (s.offsets.partition_point(|&v|v<bottom)+8).min(s.items.len());
        if s.range == Some((first, end)) {return Ok(())}
        s.range = Some((first, end));
        let list = self.find("#cn-list")?;
        if s.card && s.items.is_empty() {list.remove_attribute("style")?;
            s.nodes.clear();
            s.header.clear();
            list.set_inner_html(&format!(r#"<div class="cn-empty">{}</div>"#, self.lang.text("No data", "暂无数据")));
            return Ok(())}
        let mut header = String::from("<div id=cn-body></div>");
        if !s.card {
            header = String::from(if s.cfg.manual {r#"<table class="manual">"#} else {"<table>"});
            header += "<thead><tr>";
            for k in &s.columns {
                let arrow = s.cfg.sorts.iter().find(|v|&v.id == k).map_or("", |v|if v.desc {icons::ARROW_DOWN_CIRCLE} else {icons::ARROW_UP_CIRCLE});
                let mut tools = String::new();
                if groupable(k) {
                    let label = self.lang.text("Group", "分组");
                    let glyph = if s.cfg.groups.contains(k) {icons::MAGNIFYING_GLASS_MINUS} else {icons::MAGNIFYING_GLASS_PLUS};
                    tools += &format!(r#"<button data-op="group-column" data-key="{k}" title="{label}" aria-label="{label}">{glyph}</button>"#);
                }
                if matches!(k.as_str(), "host"|"sniff") {
                    let label = self.lang.text("Pin", "固定");
                    let glyph = if s.cfg.pinned.get(k).is_some_and(|v|v == "left") {icons::X_MARK} else {icons::MAP_PIN};
                    tools += &format!(r#"<button data-op="pin-column" data-key="{k}" title="{label}" aria-label="{label}">{glyph}</button>"#);
                }
                let handle = if s.cfg.manual {format!(r#"<span data-op="resize" data-resize="{k}"></span>"#)} else {String::new()};
                header += &format!(r#"<th {} data-op="sort" data-key="{k}"><div>{}{arrow}{tools}</div>{handle}</th>"#, attrs(s, k), title(k, self.lang));
            }
            header += "</tr></thead><tbody class=cn-space-top><tr class=cn-space><td></td></tr></tbody><tbody id=cn-body></tbody><tbody class=cn-space-bottom><tr class=cn-space><td></td></tr></tbody></table>";
        }
        if !s.card && s.items.is_empty() {
            header+=&format!(r#"<div class="cn-empty">{}{}</div>"#,icons::CIRCLE_STACK,self.lang.text("No data","暂无数据"));
        }
        if header != s.header {list.set_inner_html(&header);
            s.header = header;
            s.nodes.clear()}
        let body = self.find("#cn-body")?;
        let doc = web_sys::window().unwrap().document().unwrap();
        let display = Display {geo:&s.geo,cfg: &s.cfg, card: s.card, backend: &s.backend, lang: self.lang};
        let marks = words(&s.search, "ig");
        // Move retained rows in place. Rebuild cells only if the displayed values changed.
        let mut old = std::mem::take(&mut s.nodes);
        let mut cursor = body.first_element_child();
        for i in first..end {
            let (id, op, key, dim, html) = match &s.items[i]{
                Item::Group(key, name, count) => {
                    let open = if s.card {s.card_open.contains(key)} else {s.cfg.expanded.contains(key)};
                    let html = if s.card {
                        format!(r#"<div><small>{}</small><div>{}</div></div><span>{count}</span>{}"#,
                            title(&s.cfg.card_group,self.lang), escape(name), icons::CHEVRON_RIGHT)
                    } else {
                        let icon=if open {icons::MAGNIFYING_GLASS_MINUS} else {icons::MAGNIFYING_GLASS_PLUS};
                        format!("<td colspan={}><div>{icon} {} ({count})</div></td>",s.columns.len(),escape(name))
                    };
                    (format!("g{key}"), "group", key, false, html)
                },
                Item::Row(index) => {
                    let (r, closed) = &s.rows[*index];
                    let mut html = String::new();
                    if s.card {
                        for line in s.cfg.lines.iter().filter(|line|!line.is_empty()) {
                            html += "<div class=cn-line>";
                            for k in line {
                                if !KEYS.contains(&k.as_str()) || (*closed && k == "close") {continue}
                                let val = display.value(r, *closed, k);
                                let arrow = match k.as_str() {"dl" => icons::ARROW_DOWN, "ul" => icons::ARROW_UP,
                                    "download" => icons::ARROW_DOWN_TRAY, "upload" => icons::ARROW_UP_TRAY, _ => ""};
                                html += &format!(r#"<div data-col="{k}" title="{}" class="{}"><i>{arrow}</i>{}</div>"#, escape(&val), if val == "0 B/s" {"is-zero"} else {""}, field(k, &val, *closed, &marks, self.lang, false)?);
                            }
                            html += "</div>";
                        }
                    } else {
                        for k in &s.columns {
                            if s.cfg.groups.contains(k) && groupable(k) {
                                html+=&format!(r#"<td {} data-col="{k}"></td>"#,attrs(s,k));
                                continue
                            }
                            let val = display.value(r, *closed, k);
                            html += &format!(r#"<td {} data-col="{k}" title="{}">{}</td>"#, attrs(s, k), escape(&val), field(k, &val, *closed, &marks, self.lang, true)?);
                        }}
                    (format!("r{}", r.id), "detail", &r.id, *closed && s.all && !s.cfg.closed_only, html)
                }};
            let (node, last) = match old.remove(&id) {Some(n) => n, None => (doc.create_element(if s.card {"div"} else {"tr"})?, String::new())};
            if html != last {
                if last.contains("ui-color-icon") || html.contains("ui-color-icon"){
                    crate::ui::patch(&node,&html)?;
                }else{node.set_inner_html(&html)}
            }
            node.toggle_attribute_with_force("data-stripe", i % 2 == 0)?;
            node.set_attribute("data-op", op)?;
            node.set_attribute("class", if op == "group" {"cn-group"} else if dim {"cn-row dim"} else {"cn-row"})?;
            if op == "group" {node.set_attribute("data-key", key)?;
                node.set_attribute("aria-expanded", if (if s.card {&s.card_open} else {&s.cfg.expanded}).contains(key) {"true"} else {"false"})?} else {node.set_attribute("data-id", key)?}
            let height = s.offsets[i+1]-s.offsets[i]-if s.card {8} else {0};
            node.set_attribute("style", &format!("height:{height}px"))?;
            if cursor.as_ref() != Some(&node) {body.insert_before(&node, cursor.as_ref().map(|v|v.as_ref()))?;}
            cursor = node.next_element_sibling();
            s.nodes.insert(id, (node, html));
        }
        for (node, _) in old.into_values() {node.remove()}
        let before = s.offsets[first];
        let after = s.offsets.last().unwrap()-s.offsets[end];
        if s.card {
            list.set_attribute("style", &format!("padding-top:{before}px;padding-bottom:calc({after}px + var(--dock) + 12px)"))?;
        } else {
            list.remove_attribute("style")?;
            self.find(".cn-space-top tr")?.set_attribute("style", &format!("height:{before}px"))?;
            self.find(".cn-space-bottom tr")?.set_attribute("style", &format!("height:{after}px"))?;
        }
        Ok(())
    }
}

enum Item {Group(String, String, usize), Row(usize)}

fn groupable(k: &str) -> bool {KEYS[1..].contains(&k) && !numeric(k) && k != "time"}

fn group(out: &mut Vec<Item>, rows: &[(Rc<Row>, bool)], d: &Display, expanded: &BTreeSet<String>, indices: Vec<usize>, groups: &[String], path: &str) {
    let Some((k, rest)) = groups.split_first() else {out.extend(indices.into_iter().map(Item::Row));
        return};
    let mut buckets = Vec::<(String, Vec<usize>)>::new();
    let mut lookup = std::collections::BTreeMap::new();
    for i in indices {
        let (r, closed) = &rows[i];
        let v = Display {card: false, ..*d}.value(r, *closed, k);
        let v = v.trim();
        let v = if v.is_empty() {d.lang.text("Unknown", "未知")} else {v};
        let at = *lookup.entry(v.to_string()).or_insert_with( || {buckets.push((v.into(), vec![]));
            buckets.len()-1});
        buckets[at].1.push(i);
    }
    for (name, children) in buckets {
        let key = format!("{path}/{k}:{}:{name}", name.len());
        out.push(Item::Group(key.clone(), name, children.len()));
        if expanded.contains(&key) {group(out, rows, d, expanded, children, rest, &key)}
    }
}

fn width(c: &Options, k: &str) -> i32 {
    c.widths.get(k).copied().unwrap_or_else( || match k {"close" => 50, "host"|"chains" => 320, "rule"|"sniff"|"geo" => 200, "time"|"port" => 100, "ul"|"dl"|"upload"|"download"|"outbound" => 80, _ => 150}).clamp(40, 1400)
}

fn attrs(s: &State, k: &str) -> String {
    let mut style = String::new();
    if s.cfg.manual {
        let w = width(&s.cfg, k);
        style = format!("width:{w}px;min-width:{w}px;max-width:{w}px;");
    }
    if let Some(side) = s.cfg.pinned.get(k).filter(|v|matches!(v.as_str(), "left"|"right")) {
            let offset: i32 = s.columns.iter().filter(|v|s.cfg.pinned.get(*v) == Some(side)).enumerate().filter_map(|(i, v)|{
                let at = s.columns.iter().filter(|v|s.cfg.pinned.get(*v) == Some(side)).position(|v|v == k)?;
                ((i<at) == (side == "left") && v != k).then( || width(&s.cfg, v))
            }).sum();
            style += &format!("position:sticky;{side}:{offset}px;z-index:1;background:var(--row-bg,var(--panel));");
    }
    format!(r#"class="{}" style="{style}""#, if numeric(k) {"num-col"} else {""})
}

fn field(k: &str, v: &str, closed: bool, marks: &[js_sys::RegExp], lang: Language, table:bool) -> Result<String> {
    if k=="geo"&&v.is_empty(){return Ok("-".into())}
    if k == "close" {return Ok(if closed {String::new()} else {button("close", title(k, lang), icons::X_MARK)})}
    let speed = matches!(k, "dl"|"ul");
    let class = if speed && v == "0 B/s" {"speed is-zero"} else if speed {"speed"} else {""};
    let split = if numeric(k) {v.rfind(' ').map(|i|i+1)} else {None};
    // RegExp offsets are UTF-16. Compute ranges once on the full string, then
    // split markup at the unit boundary without changing the matched text.
    let mut spans = vec![];
    if !marks.is_empty() {
        let value = js_sys::JsString::from(v);
        for re in marks {
            re.set_last_index(0);
            for found in value.match_all(re) {
                let m = found?;
                let start = js_sys::Reflect::get(&m, &"index".into())?.as_f64().unwrap_or_default() as usize;
                let n = js_sys::Reflect::get_u32(&m, 0)?.unchecked_into::<js_sys::JsString>().length() as usize;
                if n>0 {spans.push((start, start+n))}
            }}
    }
    let mut h = format!(r#"<span class="num {class}">"#);
    if table&&k=="outbound"{h+=&crate::color_icon::icon(v,16,4,0);}
    if spans.is_empty() && k != "chains" {
        if let Some(i) = split {h += &escape(&v[..i]);
            h += "<span class=\"unit\">";
            h += &escape(&v[i..]);
            h += "</span>"} else {h += &escape(v)}
    } else {
        spans.sort_unstable();
        let mut marked = false;
        let mut pos = 0;
        let mut cursor = 0;
        for (i, ch) in v.char_indices() {
            while cursor<spans.len() && spans[cursor].1<=pos {cursor += 1}
            let hit = spans.get(cursor).is_some_and(|&(a, b)|pos>=a && pos<b);
            if marked && (!hit || Some(i) == split) {h += "</mark>";
                marked = false}
            if Some(i) == split {h += "<span class=\"unit\">"}
            if hit && !marked {h += "<mark>";
                marked = true}
            if k=="chains"&&(i==0||v[..i].ends_with(" → ")){
                let name=v[i..].split(" → ").next().unwrap_or_default();
                h+=&crate::color_icon::icon(name,16,4,0);
            }
            // Retain the original separator in copied text and in UTF-16 offsets.
            if k == "chains" && ch == '→' && v[..i].ends_with(' ') && v[i..].starts_with("→ ") {
                h += r#"<span class="cn-separator">→"#;
                h += icons::ARROW_RIGHT_CIRCLE;
                h += "</span>";
            } else {h += &escape(&ch.to_string())}
            pos += ch.len_utf16();
        }
        if marked {h += "</mark>"} if split.is_some() {h += "</span>"}
    }
    h += "</span>";
    Ok(h)
}

pub(crate) fn saved_options(storage:Option<&Storage>)->Options{
    let mut cfg:Options=storage.and_then(|s|crate::migration::read(s,KEY)).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
    cfg.migrate_labels();
    cfg
}

// 拓扑使用同一份来源标签、运行时筛选和字段匹配，忽略连接页暂停快照。
pub(crate) fn topology(session:&Session,cfg:&Options,lang:Language,apply:bool,mobile:bool,geo:&mut crate::geo::Geo)->Vec<[String;4]>{
    let f=&session.connection_filters;
    let data=&session.data.connections.live;
    let backend=session.profile.as_ref().map_or("",|b|&b.id);
    let card=cfg.mode=="card"||cfg.mode=="auto"&&mobile;
    let search=words(&f.search,"i");
    let exclude=if cfg.quick{words(&cfg.exclude,"i")}else{vec![]};
    let enabled=apply&&(!search.is_empty()||!exclude.is_empty())&&if card{
        cfg.card_group=="geo"||cfg.lines.iter().flatten().any(|k|k=="geo")
    }else{cfg.columns.iter().any(|k|k=="geo")};
    geo.sync(enabled,session.generation,lang,data);
    let display=Display{geo,cfg,card,backend,lang};
    let mut paths=Vec::new();
    for id in &data.order{
        let Some(r)=data.active.get(id)else{continue};
        let Some(exit)=r.chain_list.first()else{continue};
        let source=cfg.label(address(&r.source).0,backend);
        if apply{
            match &f.source{
                SourceFilter::Invalid=>continue,
                SourceFilter::Address(ip) if cfg.label(ip,backend)!=source=>continue,
                _=>{}
            }
            if !matches_filters(&display,r,false,enabled,&search,&exclude,None){continue}
        }
        paths.push([source,r.rule.clone(),r.chain_list.last().unwrap().clone(),exit.clone()]);
    }
    paths
}
