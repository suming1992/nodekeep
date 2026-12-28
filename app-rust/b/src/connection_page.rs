use crate::{browser::Listener, connection_fields::*, icons, logs::words, session::Session, settings::Language, wire::ConnectionRow as Row};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlInputElement, Storage, Event};
type Result<T = ()> = std::result::Result<T, JsValue>;
const KEY: &str = "nodekeep-rust-b/connections-v1";
// Runtime filters survive navigation and backend changes, but not a reload.
#[derive(Clone, Default)]
pub struct Filters {
    all: bool,
    search: String,
    sources: Option<BTreeSet<String>>,
}

#[derive(Default)]
struct State {
    active_count: usize,
    pressed: Option<i32>,
    resize: Option<(String, i32, i32)>, card_open: BTreeSet<String>, busy: BTreeSet<String>, range: Option<(usize, usize)>, nodes: std::collections::HashMap<String, (Element, String)>, header: String,
    items: Vec<Item>, offsets: Vec<i32>, targets: Vec<String>, columns: Vec<String>,
    cfg: Options, all: bool, search: String, sources: Option<BTreeSet<String>>,
    revision: Option<(u64, u64, bool)>, card: bool, rows: Vec<(Rc<Row>, bool)>, backend: String,
}

pub struct Page {
    root: Element, session: Rc<RefCell<Session>>, lang: Language, storage: Option<Storage>,
    state: RefCell<State>, listeners: RefCell<Vec<Listener>>,
}

fn selected(b: bool) -> &'static str {if b {" selected"} else {""}}

fn checked(b: bool) -> &'static str {if b {" checked"} else {""}}

fn option(k: &str, v: &str, c: bool) -> String {format!(r#"<option value="{}"{}>{}</option>"#, escape(k), selected(c), escape(v))}

fn button(id: &str, name: &str, icon: &str) -> String {format!(r#"<button type="button" data-op="{id}" aria-label="{name}" title="{name}">{icon}</button>"#)}

impl Page {

    pub fn mount(doc: &Document, session: Rc<RefCell<Session>>, lang: Language, storage: Option<Storage>) -> Result<Rc<Self>> {
        let root = doc.get_element_by_id("connections").ok_or(JsValue::NULL)?;
        let cfg = storage.as_ref().and_then(|s|s.get_item(KEY).ok().flatten()).and_then(|s|serde_json::from_str(&s).ok()).unwrap_or_default();
        let Filters {all, search, sources} = session.borrow().connection_filters.clone();
        let page = Rc::new(Self {root, session, lang, storage, state: RefCell::new(State {cfg, all, search, sources, ..Default::default()}), listeners: RefCell::new(vec![])});
        let t = |a, b|lang.text(a, b);
        page.root.set_inner_html(&format!(r#"<div class="cn-tools"><div class="cn-tabs"><button data-op="active"></button><button data-op="all"></button></div>
 <div id="cn-order"></div><button data-op="sources"></button><div id="cn-search-box">{}<input id="cn-search" type="search" list="cn-history" autocomplete="off" placeholder="{}">{}</div><datalist id="cn-history"></datalist>
 <div class="cn-actions">{}{}{}{}</div></div>
 <div id="cn-settings" hidden></div><div id="cn-message" role="status"></div>
 <div id="cn-scroll"><div id="cn-list"></div></div><div id="cn-detail"></div>"#,
        button("scope", t("Search displayed columns", "仅搜索展示的列"), icons::FUNNEL),
        t("Search | Regex", "搜索 | Regex"), button("clear", t("Clear", "清空"), icons::X_MARK),
        button("settings", t("Settings", "设置"), icons::WRENCH_SCREWDRIVER), button("quick", t("Quick filter", "快速过滤"), icons::LINK), button("pause", t("Pause", "暂停"), icons::PAUSE), button("batch", t("Close connections", "断开连接"), icons::X_MARK)));
        page.find("#cn-search")?.unchecked_ref::<HtmlInputElement>().set_value(&page.state.borrow().search);
        for name in ["pointerdown", "click", "input", "change", "contextmenu", "keydown"]{
            let weak = Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(&page.root, name, move|e|{if let Some(p) = weak.upgrade() {let _ = p.event(e);}})?);
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&page.find("#cn-scroll")?.into(), "scroll", move |_|{
            if let Some(p) = weak.upgrade() && let Ok(mut s) = p.state.try_borrow_mut() {let _ = p.paint(&mut s);}
        })?);
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&web_sys::window().unwrap(), "resize", move |_|{
            if let Some(p) = weak.upgrade() {p.state.borrow_mut().revision = None;
                let _ = p.refresh();}
        })?);
        for name in ["pointerdown", "pointermove", "pointerup", "pointercancel", "dblclick"]{
            let weak = Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(doc, name, move|e|{
                if let Some(p) = weak.upgrade() {
                    if matches!(name, "pointerup"|"pointercancel") {p.release(&e)}
                    let _ = p.resize(e);
                }
            })?);
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&web_sys::window().unwrap(), "blur", move |_| {
            if let Some(p) = weak.upgrade() {p.state.borrow_mut().pressed = None;}
        })?);
        page.history()?;
        Ok(page)
    }

    fn find(&self, sel: &str) -> Result<Element> {self.root.query_selector(sel)?.ok_or(JsValue::NULL)}

    fn save(&self, s: &State) {
        if let Some(store) = &self.storage && let Ok(json) = serde_json::to_string(&s.cfg) {let _ = store.set_item(KEY, &json);}
    }

    fn history(&self) -> Result {
        self.find("#cn-history")?.set_inner_html(&self.state.borrow().cfg.history.iter().map(|v|option(v, v, false)).collect::<String>());
        Ok(())
    }

    fn panel(&self, op: &str) -> Result {
        let panel = self.find("#cn-settings")?;
        if panel.get_attribute("data-panel").as_deref() == Some(op) && !panel.has_attribute("hidden") {panel.set_attribute("hidden", "")?;
            return Ok(())}
        let s = self.state.borrow();
        let c = &s.cfg;
        let t = |a, b|self.lang.text(a, b);
        let mut html = String::new();
        if op == "tabs" {
            html += &button("mixed", t("All", "全部"), t("All", "全部"));
            html += &button("closed-only", t("Closed", "已关闭"), t("Closed", "已关闭"));
        } else if op == "sources" {
            let session = self.session.borrow();
            let data = session.data.connections.published();
            html += &button("any", t("Any", "不限"), t("Any", "不限"));
            html += &button("none", t("None", "清空"), t("None", "清空"));
            let mut ips = data.active.values().filter(|_|!s.all || !s.cfg.closed_only)
            .chain(data.closed.iter().filter(|_|s.all)).map(|r|address(&r.source).0).collect::<Vec<_>>();
            ips.sort_by_key(|ip|(ip.parse::<std::net::IpAddr>().ok(), ip.to_string()));
            ips.dedup();
            for ip in ips {
                html += &format!(r#"<label><input type="checkbox" data-field="ip" value="{}"{}>{} ({})</label>"#, escape(ip), checked(s.sources.as_ref().is_none_or(|a|a.contains(ip))), escape(&c.label(ip, &s.backend)), escape(ip));
            }
        } else {
            html += &format!(r#"<label>{}<select data-field="mode">{}{}{}</select></label>"#, t("Layout", "布局"), option("auto", t("Auto", "自动"), c.mode == "auto"), option("table", t("Table", "表格"), c.mode == "table"), option("card", t("Card", "卡片"), c.mode == "card"));
            for (id, name, v) in [("hidden", t("Search hidden columns", "搜索隐藏列"), c.hidden), ("full", t("Full chain", "完整代理链"), c.full), ("reverse", t("Reverse chain", "反转代理链"), c.reverse), ("closed", t("Closed only", "只看已关闭"), c.closed_only)]{
                html += &format!(r#"<label><input data-field="{id}" type="checkbox"{}>{name}</label>"#, checked(v));
            }
            html += &format!(r#"<label>{}<input data-field="exclude" value="{}"></label><label>{}<textarea data-field="labels" placeholder="IP=label">{}</textarea></label>"#, t("Quick filter", "快速过滤"), escape(&c.exclude), t("Source labels · one per line", "来源标签 · 每行一项"), escape(c.labels.get(&s.backend).map(String::as_str).unwrap_or("")));
            html += &self.layout_settings(&s);
        }
        panel.set_inner_html(&html);
        panel.set_attribute("data-panel", op)?;
        panel.remove_attribute("hidden")?;
        Ok(())
    }

    // A pointerup precedes click. Keep the DOM and its request snapshot intact
    // through click dispatch, including when the connection stream has advanced.
    fn release(self: &Rc<Self>, e: &Event) {
        let Some(pointer) = e.dyn_ref::<web_sys::PointerEvent>() else {return};
        let id = pointer.pointer_id();
        if self.state.borrow().pressed != Some(id) {return}
        let weak = Rc::downgrade(self);
        let release = wasm_bindgen::closure::Closure::once_into_js(move || {
            if let Some(p) = weak.upgrade() && p.state.borrow().pressed == Some(id) {
                p.state.borrow_mut().pressed = None;
                let _ = p.refresh();
            }
        });
        let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(release.unchecked_ref(), 0);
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
        let mut s = self.state.borrow_mut();
        if e.type_() == "pointerdown" {
            if let Some(pointer) = e.dyn_ref::<web_sys::PointerEvent>()
                && pointer.is_primary() && pointer.button() == 0
                && target.closest(".cn-row,[data-op=batch],.cn-group")?.is_some() {
                s.pressed = Some(pointer.pointer_id());
            }
            // Keep focus in the input so clearing cannot commit a history entry.
            if target.closest("[data-op=clear]")?.is_some() {e.prevent_default()}
            return Ok(())
        }
        if e.type_() == "contextmenu" {
            if let Some(cell) = target.closest("td[data-col]")?{e.prevent_default();
                crate::connection_detail::copy(cell.get_attribute("title").unwrap_or_default());}
            return Ok(())
        }
        if e.type_() == "keydown" && e.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|k|k.key() == "Escape") {
            self.find("#cn-settings")?.set_attribute("hidden", "")?;
            return Ok(())
        }
        if target.id() == "cn-search" {
            let value = target.unchecked_ref::<HtmlInputElement>().value();
            match e.type_().as_str() {
                "input" => s.search = value,
                "change" if !value.is_empty() => {s.cfg.history.retain(|v|v != &value);
                    s.cfg.history.insert(0, value);
                    s.cfg.history.truncate(30);
                    self.save(&s);
                    drop(s);
                    return self.history()},
                _ => return Ok(())
            }
        } else if e.type_() == "change" {
            let Some(key) = target.get_attribute("data-field")else {return Ok(())};
            let input = target.dyn_ref::<HtmlInputElement>();
            let on = input.is_some_and(|i|i.checked());
            let value = js_sys::Reflect::get(&target, &"value".into())?.as_string().unwrap_or_default();
            match key.as_str() {
                "mode" => s.cfg.mode = value, "hidden" => s.cfg.hidden = on, "full" => s.cfg.full = on, "reverse" => s.cfg.reverse = on, "closed" => s.cfg.closed_only = on, "exclude" => s.cfg.exclude = value,
                "labels" => {let id = s.backend.clone();
                    s.cfg.labels.insert(id, value);},
                "ip" => {let session = self.session.borrow();
                    let data = session.data.connections.published();
                    let all = s.all;
                    let closed_only = s.cfg.closed_only;
                    let set = s.sources.get_or_insert_with( || data.active.values().filter(|_|!all || !closed_only).chain(data.closed.iter().filter(|_|all)).map(|r|address(&r.source).0.to_string()).collect());
                    if on {set.insert(value);} else {set.remove(&value);}},
                _ => self.change_layout(&mut s, &key, &value, on)
            }
        } else if e.type_() == "click" {
            let Some(node) = target.closest("[data-op]")? else {return Ok(())};
            let op = node.get_attribute("data-op").unwrap_or_default();
            match op.as_str() {
                "clear" => {
                    let input = self.find("#cn-search")?.unchecked_into::<HtmlInputElement>();
                    input.set_value("");
                    s.search.clear();
                    input.remove_attribute("list")?;
                    input.set_attribute("list", "cn-history")?;
                },
                "scope" => {
                    s.cfg.hidden = !s.cfg.hidden;
                    if let Some(el) = self.root.query_selector("[data-field=hidden]")? {
                        el.unchecked_ref::<HtmlInputElement>().set_checked(s.cfg.hidden);
                    }
                },
                "toggle-groups" => {
                    if s.card_open.is_empty() {s.card_open = s.items.iter().filter_map(|v|if let Item::Group(key, _, _) = v {Some(key.clone())} else {None}).collect()} else {s.card_open.clear()}
                },
                "direction" => s.cfg.desc = !s.cfg.desc,
                "active" => {s.all = false;
                    self.find("#cn-settings")?.set_attribute("hidden", "")?},
                "all" => {if s.all {drop(s);
                        return self.panel("tabs")}s.all = true;},
                "mixed"|"closed-only" => {s.cfg.closed_only = op == "closed-only";
                    self.find("#cn-settings")?.set_attribute("hidden", "")?},
                "pause" => self.session.borrow_mut().data.connections.toggle(),
                "quick" => s.cfg.quick = !s.cfg.quick,
                "settings"|"sources" => {drop(s);
                    return self.panel(&op)},
                "any"|"none" => {s.sources = if op == "any" {None} else {Some(BTreeSet::new())};
                    self.find("#cn-settings")?.set_attribute("hidden", "")?;},
                _ => {drop(s);
                    return self.action(&op, node, e)}
            }
        } else {return Ok(())}
        s.revision = None;
        self.session.borrow_mut().connection_filters = Filters {
            all: s.all, search: s.search.clone(), sources: s.sources.clone(),
        };
        self.save(&s);
        drop(s);
        self.find("#cn-scroll")?.set_scroll_top(0);
        self.refresh()
    }

    fn icon_button(&self, op: &str, label: &str, svg: &str) -> Result<Element> {
        let el = self.find(&format!("[data-op={op}]"))?;
        if el.get_attribute("aria-label").as_deref() != Some(label) {
            el.set_attribute("aria-label", label)?;
            el.set_attribute("title", label)?;
            el.set_inner_html(svg);
        }
        Ok(el)
    }

    pub fn refresh(&self) -> Result {
        let session = self.session.borrow();
        let c = &session.data.connections;
        let mut s = self.state.borrow_mut();
        let card = s.cfg.mode == "card" || (s.cfg.mode == "auto" && web_sys::window().unwrap().inner_width()?.as_f64().unwrap_or(1024.)<=768.);
        let rev = (session.generation, if c.paused() {u64::MAX} else {session.data.revisions[2]}, card);
        if s.revision.is_some_and(|r|r.0 != session.generation) {self.find("#cn-detail")?.set_text_content(None);
            s.busy.clear();
            self.find("#cn-message")?.set_text_content(None);}
        let batch = self.find("[data-op=batch]")?;
        if s.busy.contains("") || session.phase != crate::session::Phase::Online || s.all && s.cfg.closed_only {batch.set_attribute("disabled", "")?} else {batch.remove_attribute("disabled")?}
        if s.pressed.is_some() && s.revision.is_some_and(|r|r.0 == session.generation) {return Ok(())}
        if s.revision == Some(rev) {return Ok(())}
        let backend = session.profile.as_ref().map(|b|b.id.as_str()).unwrap_or("");
        if s.backend != backend {
            s.card_open.clear();
            s.backend = backend.into();
            self.find("#cn-settings")?.set_attribute("hidden", "")?;
            self.find("#cn-detail")?.set_text_content(None);}
        s.card = card;
        s.revision = Some(rev);
        let data = c.published();
        s.active_count = data.active.len();
        let cfg = &s.cfg;
        let display = Display {cfg, card, backend, lang: self.lang};
        let search = words(&s.search, "i");
        let exclude = if cfg.quick {words(&cfg.exclude, "i")} else {vec![]};
        let visible = if card {cfg.lines.iter().flatten().collect::<Vec<_>>()} else {cfg.columns.iter().collect()};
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
                if s.sources.as_ref().is_some_and(|v|!v.contains(address(&r.source).0)) {continue}
                let matches = |words: &[js_sys::RegExp], all: bool|words.iter().all(|re|KEYS[1..].iter().filter(|k|**k != "geo").any(|k|(all || visible.iter().any(|x|x.as_str() == *k)) && re.test(&display.value(r, closed, k))));
                if !exclude.is_empty() && matches(&exclude, true) || !matches(&search, cfg.hidden) {continue}
                counts[closed as usize] += 1;
                if if closed {s.all} else {!s.all || !cfg.closed_only}{rows.push((r.clone(), closed))}
            }}
        let t = |a, b|self.lang.text(a, b);
        let count = |n: usize, total: usize|if n == total {n.to_string()} else {format!("{n} / {total}")};
        for (key, label, n, active) in [("active", t("Active", "活跃"), count(counts[0], data.active.len()), !s.all), ("all", if cfg.closed_only {t("Closed", "已关闭")} else {t("All", "全部")}, if cfg.closed_only {count(counts[1], data.closed.len())} else {count(counts[0]+counts[1], data.active.len()+data.closed.len())}, s.all)]{
            let el = self.find(&format!("[data-op={key}]"))?;
            let text = if active {format!("{label} {n}{}", if key == "all" {icons::CHEVRON_DOWN} else {""})} else {label.into()};
            el.set_inner_html(&text);
            el.set_attribute("aria-pressed", if active {"true"} else {"false"})?;
        }
        self.root.set_attribute("data-layout", if card {"card"} else {"table"})?;
        let source = self.find("[data-op=sources]")?;
        source.set_text_content(Some(&s.sources.as_ref().map(|set|set.iter().map(|ip|cfg.label(ip, backend)).collect::<Vec<_>>().join(", ")).unwrap_or_else( || t("All", "全部").into())));
        let order = self.find("#cn-order")?;
        if card {
            let choices = ["host", "rule", "chains", "source", "type", "user", "time", "dl", "ul", "download", "upload"].iter().map(|k|option(k, title(k, self.lang), *k == cfg.sort)).collect::<String>();
            let choice = format!("{}{}{}", cfg.sort, cfg.desc, cfg.card_group);
            if order.get_attribute("data-order") != Some(choice.clone()) {
                order.set_attribute("data-order", &choice)?;
                order.set_inner_html(&format!(r#"<select data-field="sort" aria-label="{}">{choices}</select><button data-op="direction"></button>{}"#,
                    t("Sort by", "排序方式"), if groupable(&cfg.card_group) {r#"<button data-op="toggle-groups"></button>"#} else {""}));
            }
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
        s.rows = rows;
        self.render(&mut s)?;
        if let Some((id, dy)) = anchor && let Some(at) = s.items.iter().position(|item|matches!(item, Item::Row(i) if s.rows[*i].0.id == id)) {
            let y = s.offsets[at]+dy;
            if top != y {scroll.set_scroll_top(y);
                self.paint(&mut s)?}
        }
        Ok(())
    }

    fn layout_settings(&self, s: &State) -> String {
        let t = |a, b|self.lang.text(a, b);
        let c = &s.cfg;
        let mut h = String::new();
        if s.card {
            let choices = KEYS.iter().filter(|k|groupable(k)).map(|k|option(k, title(k, self.lang), *k == c.card_group)).collect::<String>();
            let lines = c.lines.iter().map(|line|line.iter().filter(|k|k.as_str() != "geo").cloned().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n");
            return format!(r#"<label>{}<select data-field="cardGroup">{}{choices}<option value="geo" disabled>GeoIP</option></select></label><label><input type="checkbox" disabled>GeoIP</label><label>{}<textarea data-field="lines">{}</textarea></label><small>{}</small>"#, t("Group by", "分组"), option("", t("None", "不分组"), c.card_group.is_empty()), t("Fields by row", "每行字段"), escape(&lines), KEYS.into_iter().filter(|v|*v != "geo").collect::<Vec<_>>().join(" "));
        }
        for (key, v, label) in [("manual", c.manual, t("Manual width", "手动列宽")), ("small", c.small, t("Compact", "小号"))]{
            h += &format!(r#"<label><input type="checkbox" data-field="{key}"{}>{label}</label>"#, checked(v));
        }
        h += &format!("<details><summary>{}</summary>", t("Columns · width · pin · group", "列顺序 · 宽度 · 固定 · 分组"));
        for k in c.columns.iter().map(String::as_str).chain(KEYS.into_iter().filter(|k|!c.columns.iter().any(|x|x == k))) {
            if !KEYS.contains(&k) {continue}
            if k == "geo" {h += &format!(r#"<fieldset disabled><label><input disabled type="checkbox">{} · {}</label><label><input disabled type="checkbox">{}</label></fieldset>"#, title(k, self.lang), t("Unavailable", "暂不可用"), t("Group", "分组"));
                continue}
            let up = t("Move up", "上移");
            let down = t("Move down", "下移");
            let pin = c.pinned.get(k).map(String::as_str).unwrap_or("");
            h += &format!(r#"<div class="cn-column"><label><input type="checkbox" data-field="show:{k}"{}>{}</label>
 <button data-op="up" data-key="{k}" title="{up}" aria-label="{up}">{}</button><button data-op="down" data-key="{k}" title="{down}" aria-label="{down}">{}</button>
 <input type="number" min="40" max="1400" data-field="width:{k}" value="{}">
 <select data-field="pin:{k}">{}{}{}</select>"#, checked(c.columns.iter().any(|v|v == k)), title(k, self.lang), icons::ARROW_UP, icons::ARROW_DOWN, width(c, k), option("", "–", pin == ""), option("left", t("Left", "左"), pin == "left"), option("right", t("Right", "右"), pin == "right"));
            if groupable(k) {h += &format!(r#"<label><input type="checkbox" data-field="group:{k}"{}>{}</label>"#, checked(c.groups.iter().any(|v|v == k)), t("Group", "分组"))}
            h += "</div>";
        }
        h += "</details>";
        h
    }

    fn change_layout(&self, s: &mut State, key: &str, value: &str, on: bool) {
        let c = &mut s.cfg;
        let (field, k) = key.split_once(':').unwrap_or((key, ""));
        match field {
            "sort" => {
                c.sort = value.into();
                c.desc = numeric(value) || value == "time";
            }, "cardGroup" => {c.card_group = value.into();
                s.card_open.clear()},
            "lines" => {let mut lines = value.lines().take(12).map(|line|line.split_whitespace().filter(|v|*v != "geo" && KEYS.contains(v)).map(String::from).collect::<Vec<_>>()).filter(|v|!v.is_empty()).collect::<Vec<_>>();
                if !lines.is_empty() {
                    for (i, line) in c.lines.iter().enumerate() {for (j, k) in line.iter().enumerate() {if k == "geo" {if i>=lines.len() {lines.resize(i+1, vec![])} let pos = j.min(lines[i].len());
                                lines[i].insert(pos, k.clone());}}}
                    c.lines = lines}},
            "small" => c.small = on, "manual" => c.manual = on,
            "show" => {if on && !c.columns.iter().any(|x|x == k) {c.columns.push(k.into())} else if !on && c.columns.len()>1 {c.columns.retain(|x|x != k)}},
            "width" => if let Ok(n) = value.parse::<i32>() {c.widths.insert(k.into(), n.clamp(40, 1400));
                c.manual = true},
            "pin" => {c.pinned.insert(k.into(), value.into());},
            "group" => {c.groups.retain(|x|x != k);
                if on && groupable(k) {c.groups.push(k.into())}c.expanded.clear()},
            _ => {}
        }
    }

    fn disconnect(self: &Rc<Self>, node: &Element, batch: bool) -> Result {
        let session = self.session.borrow();
        if !session.wanted || session.phase != crate::session::Phase::Online {return Ok(())}
        let Some(backend) = session.profile.as_ref()else {return Ok(())};
        let mut s = self.state.borrow_mut();
        let generation = session.generation;
        if s.revision.map(|r|r.0) != Some(generation) || s.backend != backend.id {return Ok(())}
        let targets = if batch {
            if s.all && s.cfg.closed_only || s.targets.is_empty() {return Ok(())}
            if s.targets.len() == s.active_count {vec![None]} else {s.targets.iter().cloned().map(Some).collect()}
        } else {
            let Some(id) = node.closest("[data-id]")?.and_then(|el|el.get_attribute("data-id"))else {return Ok(())};
            if id.is_empty() || !s.targets.contains(&id) {return Ok(())}
            vec![Some(id)]
        };
        let token = if batch {String::new()} else {targets[0].clone().unwrap_or_default()};
        if !s.busy.insert(token.clone()) {return Ok(())}
        node.set_attribute("disabled", "")?;
        let window = web_sys::window().unwrap();
        let calls = js_sys::Array::new();
        let mut failed = false;
        for id in targets {
            match crate::transport::disconnect(&window, backend, id.as_deref()) {
                Ok(call) => {calls.push(&call);}, Err(_) => failed = true
            }
        }
        let done = js_sys::Promise::all_settled(&calls);
        let weak = Rc::downgrade(self);
        let node = node.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let result = wasm_bindgen_futures::JsFuture::from(done).await;
            failed|=match result {
                Ok(items) => js_sys::Array::from(&items).iter().any(|v|js_sys::Reflect::get(&v, &"status".into()).ok().and_then(|v|v.as_string()).as_deref() != Some("fulfilled")),
                Err(_) => true
            };
            if let Some(p) = weak.upgrade() && p.session.borrow().generation == generation {
                p.state.borrow_mut().busy.remove(&token);
                let _ = node.remove_attribute("disabled");
                if let Ok(el) = p.find("#cn-message") {el.set_text_content(failed.then( || p.lang.text("Some connections could not be closed", "部分连接未能断开")))}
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
                if s.revision.map(|r|r.0) != Some(session.generation) {return Ok(())}
                let display = Display {cfg: &s.cfg, backend: &s.backend, lang: self.lang, card: false};
                let panel = self.find("#cn-detail")?;
                let _ = node.set_attribute("tabindex", "-1");
                let _ = node.unchecked_ref::<web_sys::HtmlElement>().focus();
                panel.set_inner_html(&crate::connection_detail::content(row, *closed, &display, &session.data.groups));
                let dialog = self.find("#cn-detail dialog")?.dyn_into::<web_sys::HtmlDialogElement>()?;
                dialog.show_modal()?;
                crate::connection_detail::lookup(self.find("#cn-geo")?, self.storage.as_ref(), &display.value(row, *closed, "destination"), self.lang);
                return Ok(())
            },
            "dismiss" => {self.find("#cn-detail dialog")?.unchecked_ref::<web_sys::HtmlDialogElement>().close();
                return Ok(())},
            "raw"|"overview" => {
                let raw = self.find("#cn-raw")?;
                let overview = self.find("#cn-overview")?;
                let (visible, hidden) = if op == "raw" {(raw, overview)} else {(overview, raw)};
                visible.remove_attribute("hidden")?;
                hidden.set_attribute("hidden", "")?;
                return Ok(())
            },
            "labels" => {
                self.find("#cn-detail dialog")?.unchecked_ref::<web_sys::HtmlDialogElement>().close();
                drop(s);
                self.find("#cn-settings")?.set_attribute("hidden", "")?;
                self.panel("settings")?;
                let area = self.find("[data-field=labels]")?.dyn_into::<web_sys::HtmlTextAreaElement>()?;
                if !key.is_empty() && !area.value().lines().any(|line|line.split_once('=').is_some_and(|(ip, _)|ip == key)) {
                    area.set_value(&format!("{}{}{}=", area.value(), if area.value().is_empty() {""} else {"\n"}, key));
                }
                area.focus()?;
                return Ok(())
            },
            "group-column" => {if s.cfg.groups.contains(&key) {s.cfg.groups.retain(|v|v != &key)} else {s.cfg.groups.push(key)}s.cfg.expanded.clear();},
            "pin-column" => {if s.cfg.pinned.get(&key).is_some_and(|v|v == "left") {s.cfg.pinned.remove(&key);} else {s.cfg.pinned.insert(key, "left".into());}},
            "sort" if key != "close" => crate::sorting::toggle(&mut s.cfg.sorts, &key, e.unchecked_ref::<web_sys::MouseEvent>().shift_key(), numeric(&key)),
            "up"|"down" => if let Some(i) = s.cfg.columns.iter().position(|v|v == &key) {
                let j = if op == "up" {i.saturating_sub(1)} else {(i+1).min(s.cfg.columns.len()-1)};
                s.cfg.columns.swap(i, j);
                self.find("#cn-settings")?.set_attribute("hidden", "")?;
            },
            "group" => {let open = if s.card {&mut s.card_open} else {&mut s.cfg.expanded};
                if !open.remove(&key) {open.insert(key);}},
            _ => return Ok(())
        }
        s.revision = None;
        self.save(&s);
        drop(s);
        self.refresh()?;
        if matches!(op, "up"|"down") {self.panel("settings")?}Ok(())
    }

    fn render(&self, s: &mut State) -> Result {
        let c = &s.cfg;
        let d = Display {cfg: c, card: s.card, backend: &s.backend, lang: self.lang};
        let sort = if s.card && c.sort != "geo" {&c.sort} else {"host"};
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
                    if key.id == "geo" || !KEYS[1..].contains(&key.id.as_str()) {continue}
                    let o = compare(a, b, &key.id);
                    if !o.is_eq() {return if key.desc != (key.id == "time") {o.reverse()} else {o}}
                }std::cmp::Ordering::Equal
            });}
        s.columns = c.columns.iter().filter(|v|v.as_str() != "geo" && KEYS.contains(&v.as_str())).cloned().collect();
        if s.columns.is_empty() {s.columns.push("host".into())}
        s.columns.sort_by_key(|k|match c.pinned.get(k).map(String::as_str) {Some("left") => 0, Some("right") => 2, _ => 1});
        let groups = if s.card {if groupable(&c.card_group) {vec![c.card_group.clone()]} else {vec![]}} else {c.groups.iter().filter(|k|groupable(k)).take(KEYS.len()).cloned().collect()};
        s.items.clear();
        group(&mut s.items, &s.rows, &d, if s.card {&s.card_open} else {&s.cfg.expanded}, (0..s.rows.len()).collect(), &groups, "");
        let mut y = 0;
        s.offsets.clear();
        for item in &s.items {s.offsets.push(y);
            y += if matches!(item, Item::Group(..)) {52} else if s.card {20+24*c.lines.iter().filter(|line|line.iter().any(|k|k != "geo")).count().max(1) as i32} else if c.small {36} else {40};}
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
        if s.items.is_empty() {list.remove_attribute("style")?;
            s.nodes.clear();
            s.header.clear();
            list.set_inner_html(&format!(r#"<div class="cn-empty">{}{}</div>"#, icons::CIRCLE_STACK, self.lang.text("No data", "暂无数据")));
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
        if header != s.header {list.set_inner_html(&header);
            s.header = header;
            s.nodes.clear()}
        let body = self.find("#cn-body")?;
        let doc = web_sys::window().unwrap().document().unwrap();
        let display = Display {cfg: &s.cfg, card: s.card, backend: &s.backend, lang: self.lang};
        let marks = words(&s.search, "ig");
        // Move retained rows in place. Rebuild cells only if the displayed values changed.
        let mut old = std::mem::take(&mut s.nodes);
        let mut cursor = body.first_element_child();
        for i in first..end {
            let (id, op, key, dim, html) = match &s.items[i]{
                Item::Group(key, name, count) => {
                    let open = if s.card {s.card_open.contains(key)} else {s.cfg.expanded.contains(key)};
                    let text = if s.card {format!("{} · {count} {}", escape(name), icons::CHEVRON_RIGHT)}
                        else {format!("{} {} · {count}", if open {icons::MAGNIFYING_GLASS_MINUS} else {icons::MAGNIFYING_GLASS_PLUS}, escape(name))};
                    let html = if s.card {format!("<small>{}</small><div>{text}</div>", title(&s.cfg.card_group, self.lang))} else {format!("<td colspan={}>{text}</td>", s.columns.len())};
                    (format!("g{key}"), "group", key, false, html)
                },
                Item::Row(index) => {
                    let (r, closed) = &s.rows[*index];
                    let mut html = String::new();
                    if s.card {
                        for line in s.cfg.lines.iter().filter(|line|line.iter().any(|k|k != "geo")) {
                            html += "<div class=cn-line>";
                            for k in line {
                                if k == "geo" || !KEYS.contains(&k.as_str()) || (*closed && k == "close") {continue}
                                let val = display.value(r, *closed, k);
                                let arrow = match k.as_str() {"dl" => icons::ARROW_DOWN, "ul" => icons::ARROW_UP,
                                    "download" => icons::ARROW_DOWN_TRAY, "upload" => icons::ARROW_UP_TRAY, _ => ""};
                                html += &format!(r#"<div data-col="{k}" title="{}" class="{}"><i>{arrow}</i>{}</div>"#, escape(&val), if val == "0 B/s" {"is-zero"} else {""}, field(k, &val, *closed, &marks, self.lang)?);
                            }
                            html += "</div>";
                        }
                    } else {
                        for k in &s.columns {
                            let val = display.value(r, *closed, k);
                            html += &format!(r#"<td {} data-col="{k}" title="{}">{}</td>"#, attrs(s, k), escape(&val), field(k, &val, *closed, &marks, self.lang)?);
                        }}
                    (format!("r{}", r.id), "detail", &r.id, *closed && s.all && !s.cfg.closed_only, html)
                }};
            let (node, last) = match old.remove(&id) {Some(n) => n, None => (doc.create_element(if s.card {"div"} else {"tr"})?, String::new())};
            if html != last {node.set_inner_html(&html)}
            node.toggle_attribute_with_force("data-stripe", i % 2 == 0)?;
            node.set_attribute("data-op", op)?;
            node.set_attribute("class", if op == "group" {"cn-group"} else if dim {"cn-row dim"} else {"cn-row"})?;
            if op == "group" {node.set_attribute("data-key", key)?;
                node.set_attribute("aria-expanded", if (if s.card {&s.card_open} else {&s.cfg.expanded}).contains(key) {"true"} else {"false"})?} else {node.set_attribute("data-id", key)?}
            let height = s.offsets[i+1]-s.offsets[i]-if s.card && op != "group" {8} else {0};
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

fn groupable(k: &str) -> bool {k != "geo" && KEYS[1..].contains(&k) && !numeric(k) && k != "time"}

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
        out.push(Item::Group(key.clone(), if d.card {name} else {format!("{} · {name}", title(k, d.lang))}, children.len()));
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
            style += &format!("position:sticky;{side}:{offset}px;z-index:1;background:var(--panel);");
    }
    format!(r#"class="{}" style="{style}""#, if numeric(k) {"num-col"} else {""})
}

fn field(k: &str, v: &str, closed: bool, marks: &[js_sys::RegExp], lang: Language) -> Result<String> {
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
