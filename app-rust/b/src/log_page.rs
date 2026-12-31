use crate::icons;
use crate::controls::{self, Action, Controls};
use crate::{browser::Listener, logs::{Logs, Row, LEVELS, words}, session::{Phase, Session}, settings::Language, sorting};
use js_sys::{JsString, RegExp, Reflect};
use std::{cell::RefCell, collections::{HashMap, HashSet}, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::Closure};
use web_sys::{Document, Element, HtmlElement, HtmlInputElement, HtmlSelectElement, MouseEvent, ResizeObserver, Storage};

type Result<T = ()> = std::result::Result<T, JsValue>;

#[derive(Default)]
struct WindowRows {
    revision: Option<u64>,
    generation: u64,
    order: Vec<usize>,
    ids: Vec<u64>,
    heights: HashMap<u64,f64>,
    offsets: Vec<f64>,
    nodes: HashMap<u64,Element>,
    entered: HashSet<u64>,
    marks: Vec<RegExp>,
    width: i32,
    last_top: i32,
    pinned_bottom: bool,
    rounding: f64,
    table: bool,
}

impl WindowRows {
    fn index(&self, top: f64) -> usize {
        self.offsets.partition_point(|&v| v <= top).saturating_sub(1)
    }

    fn measure(&mut self) {
        self.offsets.clear();
        self.offsets.push(0.);
        let mut height = 0.;
        for id in &self.ids {
            height += self.heights.get(id).copied().unwrap_or(if self.table {36.} else {67.25});
            self.offsets.push(height);
        }
    }

    fn filter(&mut self, logs: &Logs) {
        let query = words(&logs.search, "i");
        self.marks = words(&logs.search, "ig");
        let hide = if logs.cfg.enabled == Some(true) {
            words(logs.cfg.hide.as_deref().unwrap_or_default(), "i")
        } else { Vec::new() };
        self.order = logs.retained.iter().enumerate().filter_map(|(i,r)| {
            ((logs.selected.is_empty() || logs.selected == r.level || crate::terminal::kind(&r.body) == logs.selected)
                && r.matches(&query) && (hide.is_empty() || !r.matches(&hide))).then_some(i)
        }).collect();
        self.table = logs.cfg.table();
        if self.table && let Some(keys) = &logs.cfg.sorting {
            // The only sortable strings are fixed-width local times and lowercase levels.
            self.order.sort_by(|&i,&j| {
                let (a,b) = (&logs.retained[i], &logs.retained[j]);
                for key in keys {
                    let cmp = match key.id.as_str() {
                        "seq" => a.seq.cmp(&b.seq),
                        "time" => a.time.cmp(&b.time),
                        "type" => a.level.cmp(b.level),
                        _ => continue,
                    };
                    if !cmp.is_eq() { return if key.desc { cmp.reverse() } else { cmp }; }
                }
                std::cmp::Ordering::Equal
            });
        }
        self.ids = self.order.iter().map(|&i| logs.retained[i].seq).collect();
        let kept: HashSet<_> = self.ids.iter().copied().collect();
        self.entered.retain(|id| kept.contains(id));
        self.heights.retain(|id,_| kept.contains(id));
        self.measure();
    }
}

pub struct LogPage {
    doc: Document,
    root: Element,
    scroll: HtmlElement,
    rows: HtmlElement,
    lang: Language,
    session: Rc<RefCell<Session>>,
    storage: Option<Storage>,
    list: RefCell<WindowRows>,
    limit: RefCell<crate::log_limit::Editor>,
    controls: RefCell<Controls>,
    history: controls::History,
    listeners: RefCell<Vec<Listener>>,
    observer: RefCell<Option<(ResizeObserver, Closure<dyn FnMut()>)>>,
}

impl Drop for LogPage {
    fn drop(&mut self) {
        if let Some((observer,_)) = self.observer.take() { observer.disconnect(); }
    }
}

impl LogPage {
    fn get(&self, id: &str) -> Element { self.doc.get_element_by_id(id).expect("mounted log control") }
    fn input(&self, id: &str) -> HtmlInputElement { self.get(id).unchecked_into() }
    fn select(&self, id: &str) -> HtmlSelectElement { self.get(id).unchecked_into() }

    pub fn mount(doc: &Document, session: Rc<RefCell<Session>>, lang: Language, storage: Option<Storage>) -> Result<Rc<Self>> {
        let root = doc.get_element_by_id("logs").ok_or("missing logs root")?;
        // Warm all printable ASCII subsets, including punctuation in structured logs.
        // Otherwise a late subset can force a second layout of an entire long row.
        // Never block mounting or suppress normal fallback and remeasurement.
        if storage.as_ref().and_then(|s| crate::migration::read(s,&crate::migration::slot("font")))
            .is_none_or(|font| font=="MiSans") {
            let load = doc.fonts().load_with_text(
                "14px MiSans-VF",
                r##" !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{|}~"##,
            );
            wasm_bindgen_futures::spawn_local(async move {
                let _ = wasm_bindgen_futures::JsFuture::from(load).await;
            });
        }
        let t = |en,zh| lang.text(en,zh);
        root.set_attribute("data-control-host","")?;
        root.set_inner_html(&format!(r#"
            <div id="log-controls">
                <select id="log-level" aria-label="{level}"></select>
                <div class="log-query">
                <select id="log-type" aria-label="{kind}"></select>
                <div class="search-box"><input type="text" id="log-search" class="ui-input" role="combobox" aria-expanded="false" aria-haspopup="listbox" autocomplete="off" placeholder="{search}" aria-label="{search}"><button id="log-clear-search" aria-label="{clear}">{cross}</button></div>
                </div>
                <div class="log-actions">
                    <button id="log-settings" data-open-dialog="log-dialog" aria-label="{settings}" aria-haspopup="dialog">{settings_icon}</button>
                    <button id="log-export" aria-label="{download}">{download_icon}</button>
                    <button id="log-hide"></button>
                    <button id="log-pause"></button>
                    <button id="log-clear" aria-label="{clear}">{cross}</button>
                </div>
            </div>
            <div id="log-scroll" tabindex="0">
                <div id="log-header" role="row">
                    <span role="columnheader"><button data-sort="seq">#{up}{down}</button></span><span role="columnheader"><button data-sort="time">{time}{up}{down}</button></span>
                    <span role="columnheader"><button data-sort="type">{level}{up}{down}</button></span><span role="columnheader" id="log-content-header">{content}</span>
                </div>
                <div id="log-rows"></div><div id="log-empty">
                    {stack}<span id="log-empty-text">{empty}</span>
                </div>
            </div>
            <dialog class="ui-dialog" id="log-dialog" aria-labelledby="log-dialog-title">
                <div class="dialog-head"><strong id="log-dialog-title">{settings}</strong><button id="log-close" data-close-dialog aria-label="close">{cross}</button></div>
                <div class="dialog-body">
                    <label>{style}<select id="log-style"><option value="card">{card}</option><option value="table">{table}</option></select></label>
                    <label>{limit}<input type="number" min="0" max="9999" id="log-limit" class="ui-input"></label>
                    <label>{rule}<input type="text" id="log-rule" class="ui-input"></label>
                    <div class="hide-check"><label for="log-enabled">{hide}</label><button type="button" id="log-help" data-tip-right aria-label="{help}" data-tip="{help}">{question}</button><input type="checkbox" role="switch" id="log-enabled" class="ui-switch"></div>
                </div>
            </dialog><div id="log-notice" class="ui-notice" role="status"></div>"#,
            stack=icons::CIRCLE_STACK,up=icons::ARROW_UP_CIRCLE,down=icons::ARROW_DOWN_CIRCLE,
            question=icons::QUESTION_MARK_CIRCLE,cross=icons::X_MARK,settings_icon=icons::WRENCH_SCREWDRIVER,download_icon=icons::ARROW_DOWN_TRAY,
            level=t("Log level","日志等级"),kind=t("Log type","日志类型"),search=t("Search | Regex","搜索 | Regex"),
            clear=t("Clear","清空"),settings=t("Log settings","日志设置"),download=t("Download","下载"),
            time=t("Time","时间"),content=t("Content","内容"),empty=t("No data","暂无数据"),
            style=t("Log style","日志样式"),card=t("Card","卡片"),table=t("Table","表格"),
            limit=t("Log retention limit","日志保留条数"),rule=t("Hide log regex","隐藏日志正则"),hide=t("Hide log","隐藏日志"),
            help=t("You can use case-insensitive regular expressions to match and hide unwanted logs.","可通过不区分大小写的正则表达式来匹配并隐藏不需要看到的日志")));
        let limit = crate::log_limit::Editor::new(session.borrow().data.logs.cfg.limit);
        let page = Rc::new(Self {
            doc: doc.clone(), root, session, lang, storage,
            scroll: doc.get_element_by_id("log-scroll").unwrap().unchecked_into(),
            rows: doc.get_element_by_id("log-rows").unwrap().unchecked_into(),
            limit: RefCell::new(limit),
            controls: RefCell::default(), history: controls::History::default(), list: RefCell::default(), listeners: RefCell::default(), observer: RefCell::default(),
        });
        {
            let session = page.session.borrow();
            let logs = &session.data.logs;
            let level = page.get("log-level");
            for name in ["trace","debug","info","warning","error"] { page.option(&level,name,name)?; }
            page.select("log-level").set_value(logs.cfg.level());
            page.select("log-style").set_value(if logs.cfg.table() {"table"} else {"card"});
            page.input("log-search").set_value(&logs.search);
            let limit = page.limit.borrow().text().to_owned();
            page.input("log-limit").set_value(&limit);
            page.input("log-rule").set_value(logs.cfg.hide.as_deref().unwrap_or_default());
        }
        for (id,label) in [("log-level",t("Log level","日志等级")),("log-type",t("Log type","日志类型")),("log-style",t("Log style","日志样式"))] {
            controls::enhance(doc,&page.select(id),label)?;
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(doc,"pointerdown",move |event| {
            if let Some(page) = weak.upgrade() && let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
                && target.closest(".ui-menu,.ui-select,#log-search,.ui-tip").ok().flatten().is_none() {
                page.controls.borrow_mut().dismiss();
            }
        })?);
        for target in [page.get("log-dialog"),page.root.query_selector(".dialog-body")?.unwrap()] {
            let weak = Rc::downgrade(&page);
            let name = if target.tag_name()=="DIALOG" {"close"} else {"scroll"};
            page.listeners.borrow_mut().push(Listener::new(&target,name,move |_| {
                if let Some(page) = weak.upgrade() {
                    if name=="close" {
                        page.controls.borrow_mut().dialog_closed(&page.get("log-dialog"));
                        let _ = page.commit_limit(crate::log_limit::Finish::Close);
                    }
                    else { let _ = page.controls.borrow().reposition(); }
                }
            })?);
        }
        if let Some(window) = doc.default_view() {
            let weak = Rc::downgrade(&page);
            page.listeners.borrow_mut().push(Listener::new(&window,"resize",move |_| {
                if let Some(page) = weak.upgrade() { let _ = page.controls.borrow().reposition(); }
            })?);
        }
        for name in ["pointermove","mouseover","mouseout","focusin","touchstart","touchmove","touchend","touchcancel","click","input","change","contextmenu","keydown","mousedown","focusout","compositionstart","compositionend"] {
            let weak = Rc::downgrade(&page);
            let listener = Listener::new(&page.root,name,move |event| {
                if let Some(page) = weak.upgrade() && let Err(_) = page.event(event) { page.failure(); }
            })?;
            page.listeners.borrow_mut().push(listener);
        }
        let weak = Rc::downgrade(&page);
        page.listeners.borrow_mut().push(Listener::new(&page.scroll,"scroll", move |_| {
            if let Some(page) = weak.upgrade() { let _ = page.draw(false); }
        })?);
        let weak = Rc::downgrade(&page);
        // A newly loaded unicode subset can change wrapping without resizing the viewport.
        if let Ok(fonts) = Reflect::get(doc, &"fonts".into())
            && let Some(target) = fonts.dyn_ref::<web_sys::EventTarget>() {
            page.listeners.borrow_mut().push(Listener::new(target,"loadingdone",move |_| {
                if let Some(page) = weak.upgrade() { let _ = page.draw(true); }
            })?);
        }
        let weak = Rc::downgrade(&page);
        let cb = Closure::<dyn FnMut()>::new(move || {
            if let Some(page) = weak.upgrade() {
                let _ = page.controls.borrow().reposition();
                let _ = page.draw(true);
            }
        });
        let observer = ResizeObserver::new(cb.as_ref().unchecked_ref())?;
        // The scrollport's content box changes when measuring rows removes
        // its scrollbar. Observe the layout inputs instead of that output.
        observer.observe(&page.root);
        observer.observe(&page.get("log-controls"));
        observer.observe(&page.get("log-dialog"));
        *page.observer.borrow_mut() = Some((observer,cb));
        page.refresh()?;
        Ok(page)
    }

    fn failure(&self) {
        self.get("log-notice").set_text_content(Some(self.lang.text("Log operation failed","日志操作失败")));
    }

    fn show_save_result(&self, failed: bool) {
        let notice = self.get("log-notice");
        if failed {
            notice.set_text_content(Some(self.lang.text("Settings could not be saved","设置保存失败")));
        } else if crate::save_notice::is_settings_save_failure(notice.text_content().as_deref()) {
            notice.set_text_content(None);
        }
    }

    fn option(&self, parent: &Element, value: &str, label: &str) -> Result {
        let option = self.doc.create_element("option")?;
        option.set_attribute("value",value)?;
        option.set_text_content(Some(label));
        parent.append_child(&option)?;
        Ok(())
    }

    fn choices(&self, logs: &Logs) -> Result {
        let select = self.get("log-type");
        select.set_text_content(None);
        self.option(&select,"",self.lang.text("All","全部"))?;
        let mut types = HashSet::new();
        let mut levels = HashSet::new();
        for row in &logs.retained {
            levels.insert(row.level);
            let kind = crate::terminal::kind(&row.body);
            if !kind.is_empty() { types.insert(kind); }
        }
        let mut types: Vec<_> = types.into_iter().collect();
        types.sort_unstable_by(|a,b| a.encode_utf16().cmp(b.encode_utf16()));
        for (label,values) in [(self.lang.text("Log level","日志等级"),LEVELS.into_iter().rev().filter(|v| levels.contains(v)).collect::<Vec<_>>()),
                               (self.lang.text("Log type","日志类型"),types)] {
            if values.is_empty() { continue; }
            let group = self.doc.create_element("optgroup")?;
            group.set_attribute("label",label)?;
            for value in values { self.option(&group,value,value)?; }
            select.append_child(&group)?;
        }
        self.select("log-type").set_value(&logs.selected);
        Ok(())
    }

    fn event_change(&self, select:&HtmlSelectElement) -> Result {
        let init = web_sys::EventInit::new();
        init.set_bubbles(true);
        select.dispatch_event(&web_sys::Event::new_with_event_init_dict("change",&init)?)?;
        Ok(())
    }

    fn open_menu(&self,target:&Element) -> Result {
        let session = self.session.borrow();
        let logs = &session.data.logs;
        if target.id()=="log-type-trigger" { self.choices(logs)?; }
        let history = (target.id()=="log-search").then(|| logs.cfg.history.as_deref().unwrap_or_default());
        self.controls.borrow_mut().open(target,history,self.lang.text("Delete","删除"))
    }

    fn event(&self, event: web_sys::Event) -> Result {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return Ok(()); };
        let id = target.id();
        let kind = event.type_();
        if kind=="click" && Controls::activate_trigger(&target)? { return Ok(()); }
        if kind=="keydown" && self.history.composing.get() {
            if target.has_attribute("data-select") { event.prevent_default(); }
            return Ok(());
        }
        let action = {
            let Ok(mut controls) = self.controls.try_borrow_mut() else { return Ok(()); };
            controls.event(&target,&event)?
        };
        match action {
            Action::Handled => return Ok(()),
            Action::Select(id,value) => {
                let select=self.select(&id);
                if select.value()!=value {
                    select.set_value(&value);
                    return self.event_change(&select);
                }
                return Ok(());
            }
            Action::Delete(value,index) => {
                if JsString::from(self.input("log-search").value()).trim().as_string().as_ref()==Some(&value) {
                    self.history.pending(false);
                }
                let mut session=self.session.borrow_mut();
                let cfg=&mut session.data.logs.cfg;
                cfg.history.get_or_insert_default().retain(|v| v!=&value);
                if cfg.save(self.storage.as_ref()).is_err() { self.failure(); }
                drop(session);
                self.open_menu(&self.get("log-search"))?;
                return self.controls.borrow_mut().clamp_active(index);
            }
            Action::History(value) => {
                self.input("log-search").set_value(&value);
                self.history.pending(true);
                self.commit_history();
                let mut session=self.session.borrow_mut();
                session.data.logs.search=value;
                session.data.logs.revision+=1;
                drop(session);
                self.scroll.set_scroll_top(0);
                self.rows.set_text_content(None);
                self.list.borrow_mut().nodes.clear();
                return self.refresh();
            }
            Action::Pass => {}
        }
        if target.has_attribute("data-select") || id=="log-search" {
            let key=event.dyn_ref::<web_sys::KeyboardEvent>().map(|e| e.key()).unwrap_or_default();
            if kind=="click" || (kind=="keydown" && (matches!(key.as_str(),"ArrowUp"|"ArrowDown")
                || (id!="log-search" && matches!(key.as_str(),"Enter"|" ")))) {
                if kind=="keydown" { event.prevent_default(); }
                if self.controls.borrow().opened(&id) { self.controls.borrow_mut().dismiss(); }
                else { self.open_menu(&target)?; }
                return Ok(());
            }
            if kind=="input" { self.controls.borrow_mut().dismiss(); }
        }
        if kind == "contextmenu" {
            if let Some(cell) = target.closest("[data-cell]")? && let Some(value) = cell.get_attribute("title")
                && !value.is_empty() && value != "-" {
                event.prevent_default();
                self.copy(value);
            }
            return Ok(());
        }
        match (kind.as_str(), id.as_str()) {
            ("compositionstart", _) => self.history.composing.set(true),
            ("compositionend", _) => self.history.composing.set(false),
            ("mousedown", "log-clear-search") => event.prevent_default(),
            ("input","log-search") => self.history.pending(true),
            ("click","log-clear-search") => self.history.pending(false),
            ("keydown","log-search") => {
                let key = event.unchecked_ref::<web_sys::KeyboardEvent>();
                if key.key() == "Enter" && !key.is_composing() && key.key_code() != 229 {
                    self.commit_history();
                }
            }
            ("focusout","log-search") => self.commit_history(),
            _ => {}
        }
        if kind == "input" && id == "log-limit" {
            self.limit.borrow_mut().edit(&self.input("log-limit").value());
            return Ok(());
        }
        if id == "log-limit" && (kind == "focusout" || kind == "keydown") {
            let reason = if kind == "keydown" {
                let key = event.unchecked_ref::<web_sys::KeyboardEvent>();
                if key.key() != "Enter" || key.is_composing() || key.key_code() == 229 { return Ok(()); }
                event.prevent_default();
                crate::log_limit::Finish::Enter
            } else {
                crate::log_limit::Finish::Focusout { focused: self.doc.has_focus()? }
            };
            return self.commit_limit(reason);
        }
        let Ok(mut session) = self.session.try_borrow_mut() else { return Ok(()); };
        let logs = &mut session.data.logs;
        let mut save = false;
        let mut level = false;
        let mut reset = true;
        match (kind.as_str(),id.as_str()) {
            ("mousedown" | "keydown","log-type") => return self.choices(logs),
            ("click","log-pause") => {
                logs.paused = !logs.paused;
                if !logs.paused { logs.flush(true); }
                reset = false;
            }
            ("click","log-clear") => logs.clear(),
            ("click","log-dismiss") => {
                self.get("log-notice").set_text_content(None);
                return Ok(());
            }
            ("click","log-export") => return logs.export(&self.doc),
            ("click","log-hide") | ("change","log-enabled") => {
                logs.cfg.enabled = Some(!logs.cfg.enabled.unwrap_or_default());
                save = true;
            }
            ("input","log-search") => logs.search = self.input("log-search").value(),
            ("click","log-clear-search") => {
                self.input("log-search").set_value("");
                logs.search.clear();
            }
            ("input","log-rule") => {
                logs.cfg.hide = Some(self.input("log-rule").value());
                save = true;
            }
            ("change","log-style") => {
                logs.cfg.style = Some(self.select("log-style").value());
                save = true;
            }
            ("change","log-type") => logs.selected = self.select("log-type").value(),
            ("change","log-level") => {
                let v = self.select("log-level").value();
                if logs.cfg.level() == v { return Ok(()); }
                logs.cfg.level = Some(v);
                level = true;
                save = true;
            }
            ("click",_) if target.has_attribute("data-sort") => {
                let key = target.get_attribute("data-sort").unwrap();
                let shift = event.unchecked_ref::<MouseEvent>().shift_key();
                let first_desc = key == "seq" || self.list.borrow().ids.is_empty();
                sorting::toggle(logs.cfg.sorting.get_or_insert_default(),&key,shift,first_desc);
                save = true;
            }
            _ => return Ok(()),
        }
        if save {
            self.show_save_result(logs.cfg.save(self.storage.as_ref()).is_err());
        }
        logs.revision += 1;
        if level { session.change_level(); }
        drop(session);
        if reset {
            self.scroll.set_scroll_top(0);
            self.list.borrow_mut().nodes.clear();
            self.rows.set_text_content(None);
        }
        self.refresh()
    }

    fn commit_limit(&self, reason: crate::log_limit::Finish) -> Result {
        let Ok(mut session) = self.session.try_borrow_mut() else { return Ok(()); };
        let outcome = {
            let mut editor = self.limit.borrow_mut();
            crate::log_limit::finish(&mut editor, reason)
        };
        let text = self.limit.borrow().text().to_owned();
        self.input("log-limit").set_value(&text);
        if let Some(crate::log_limit::Commit::Saved(value)) = outcome {
            let logs = &mut session.data.logs;
            logs.cfg.limit = Some(value);
            self.show_save_result(logs.cfg.save(self.storage.as_ref()).is_err());
            logs.revision += 1;
            drop(session);
            return self.refresh();
        }
        Ok(())
    }

    fn commit_history(&self) {
        let Ok(mut session) = self.session.try_borrow_mut() else { return; };
        let cfg = &mut session.data.logs.cfg;
        if !self.history.commit(&self.input("log-search").value(),&mut cfg.history) { return; }
        if cfg.save(self.storage.as_ref()).is_err() { self.failure(); }
    }

    fn copy(&self, value: String) {
        controls::copy(value,self.get("log-notice"),self.lang);
    }

    // A storage event is not navigation. Preserve local search, focus,
    // modal state and the current row, including across a style change.
    pub fn sync_settings(&self) -> Result {
        let session = self.session.borrow();
        let cfg = &session.data.logs.cfg;
        self.select("log-level").set_value(cfg.level());
        self.select("log-style").set_value(if cfg.table() { "table" } else { "card" });
        {
            let input = self.input("log-limit");
            let focused = input.matches(":focus")?;
            let mut editor = self.limit.borrow_mut();
            editor.sync(cfg.limit, focused);
            if !focused && input.value() != editor.text() { input.set_value(editor.text()); }
        }
        {
            let input = self.input("log-rule");
            let value = cfg.hide.clone().unwrap_or_default();
            if !input.matches(":focus")? && input.value() != value { input.set_value(&value); }
        }
        drop(session);
        for id in ["log-search","log-level-trigger","log-style-trigger"] {
            if self.controls.borrow().opened(id) { self.open_menu(&self.get(id))?; }
        }
        self.refresh()
    }

    pub fn refresh(&self) -> Result {
        let session = self.session.borrow();
        let logs = &session.data.logs;
        let empty = crate::log_limit::empty_message(logs.cfg.limit, self.lang == Language::Chinese);
        let empty_label = self.get("log-empty-text");
        if empty_label.text_content().as_deref() != Some(empty) { empty_label.set_text_content(Some(empty)); }
        self.select("log-level").set_disabled(session.phase == Phase::Connecting);
        controls::sync(&self.select("log-level"))?;
        if self.list.borrow().revision == Some(logs.revision) { return Ok(()); }
        let hidden = logs.cfg.enabled.unwrap_or_default();
        self.input("log-enabled").set_checked(hidden);
        for (id,symbol,label) in [
            ("log-hide",if hidden {icons::LINK_SLASH} else {icons::LINK}, if hidden {self.lang.text("Show log","显示日志")} else {self.lang.text("Hide log","隐藏日志")}),
            ("log-pause",if logs.paused {icons::PLAY} else {icons::PAUSE}, if logs.paused {self.lang.text("Resume","继续")} else {self.lang.text("Pause","暂停")}),
        ] {
            let button = self.get(id);
            if button.get_attribute("aria-label").as_deref() != Some(label) {
                button.set_inner_html(symbol);
            }
            button.set_attribute("aria-label",label)?;
            if id == "log-hide" { button.set_attribute("data-tip",label)?; }
        }
        self.root.toggle_attribute_with_force("data-motion",logs.cfg.animation.unwrap_or(true))?;
        self.root.set_attribute("data-style",if logs.cfg.table() {"table"} else {"card"})?;
        self.root.set_attribute("data-size",logs.cfg.density.as_deref().unwrap_or("large"))?;
        if logs.cfg.table() {
            self.scroll.set_attribute("role","table")?;
            self.rows.set_attribute("role","rowgroup")?;
        } else {
            self.scroll.remove_attribute("role")?;
            self.rows.remove_attribute("role")?;
        }
        for key in ["seq","time","type","payload"] {
            let el = if key == "payload" { self.get("log-content-header") }
                else { self.root.query_selector(&format!("[data-sort={key}]"))?.unwrap().parent_element().unwrap() };
            let sort = logs.cfg.sorting.iter().flatten().find(|s| s.id == key);
            el.set_attribute("aria-sort", sort.map_or("none",|s| if s.desc {"descending"} else {"ascending"}))?;
        }
        if logs.selected.is_empty() {
            self.select("log-type").set_value("");
            let select = self.select("log-type");
            if select.length() == 0 { self.option(&select,"",self.lang.text("All","全部"))?; }
        } else { self.choices(logs)?; }
        controls::sync(&self.select("log-type"))?;
        controls::sync(&self.select("log-style"))?;
        drop(session);
        if self.controls.borrow().opened("log-type-trigger") { self.open_menu(&self.get("log-type-trigger"))?; }
        self.controls.borrow().reposition()?;
        self.draw(false)
    }

    fn draw(&self, resized: bool) -> Result {
        self.draw_once(resized)?;
        // Settle one scrollbar transition without feeding the observer.
        if self.list.borrow().width != self.scroll.client_width() {
            self.draw_once(true)?;
        }
        Ok(())
    }

    fn draw_once(&self, resized: bool) -> Result {
        let Ok(session) = self.session.try_borrow() else { return Ok(()); };
        let logs = &session.data.logs;
        let mut list = self.list.borrow_mut();
        let width = self.scroll.client_width();
        let current = self.scroll.scroll_top();
        let moved = current != list.last_top;
        // Only a downward scroll can acquire the bottom edge. A redraw at the
        // same position must preserve a reader's decision to move even 1px up.
        let bottom = !list.table && !logs.cfg.table() && list.generation == logs.generation
            && current > 0 && if moved {
                current > list.last_top && self.scroll.scroll_height() - self.scroll.client_height() - current <= 1
            } else { list.pinned_bottom };
        // Keep the fractional offset across inserts instead of rounding every new row.
        let mut top = current as f64;
        if !moved && current > 0 && !bottom { top += list.rounding; }
        let visible_tail = if bottom {
            (list.offsets.last().copied().unwrap_or_default() - top).max(0.)
        } else { 0. };
        let mut anchor = list.index(top);
        let mut within = top - list.offsets.get(anchor).copied().unwrap_or_default();
        let changed = list.revision != Some(logs.revision);
        if list.generation != logs.generation || list.table != logs.cfg.table() || width != list.width || resized {
            if list.generation != logs.generation || list.table != logs.cfg.table() {
                if list.generation != logs.generation { top = 0.; }
                list.entered.clear();
                list.nodes.clear();
                self.rows.set_text_content(None);
            }
            // Keep live nodes and their one-shot animations during font/viewport remeasurement.
            list.width = width;
            list.heights.clear();
            if !changed { list.measure(); }
        }
        if changed {
            let id = list.ids.get(anchor).copied();
            list.filter(logs);
            list.generation = logs.generation;
            list.revision = Some(logs.revision);
            if let Some(id) = id && top > 0. {
                anchor = list.ids.iter().position(|&v| v == id).unwrap_or_else(|| list.index(top));
            }
            self.get("log-empty").toggle_attribute_with_force("hidden",!list.ids.is_empty())?;
        }
        if top <= 0. { anchor = 0; within = 0.; }
        anchor = anchor.min(list.ids.len().saturating_sub(1));
        let viewport = self.scroll.client_height() as f64;
        for _ in 0..3 {
            if bottom {
                // Recompute the visible range from the end after each measurement pass.
                // The old tail span excludes the existing safe-area padding.
                top = (list.offsets.last().copied().unwrap_or_default() - visible_tail).max(0.);
                anchor = list.index(top).min(list.ids.len().saturating_sub(1));
                within = top - list.offsets[anchor];
            } else {
                top = (list.offsets[anchor] + within).max(0.);
            }
            let start = anchor.saturating_sub(24);
            let end = (list.index(top + viewport) + 25).min(list.ids.len());
            let wanted: HashSet<_> = list.ids[start..end].iter().copied().collect();
            list.nodes.retain(|id,node| {
                if wanted.contains(id) { true } else { node.remove(); false }
            });
            let mut dirty = false;
            for i in (start..end).rev() {
                let id = list.ids[i];
                if !list.nodes.contains_key(&id) {
                    let node = self.row(&logs.retained[list.order[i]],list.table,&list.marks)?;
                    let next = list.ids.get(i+1).and_then(|id| list.nodes.get(id));
                    self.rows.insert_before(&node,next.map(|el| el.as_ref()))?;
                    list.nodes.insert(id,node);
                }
            }
            for i in start..end {
                let id = list.ids[i];
                let el = &list.nodes[&id];
                if list.heights.contains_key(&id) { continue; }
                // Reading computed height excludes the mobile entry transform.
                let h = self.doc.default_view()
                    .and_then(|w| w.get_computed_style(el).ok().flatten())
                    .and_then(|s| s.get_property_value("height").ok())
                    .and_then(|v| v.trim_end_matches("px").parse::<f64>().ok())
                    .unwrap_or_else(|| el.get_bounding_client_rect().height())
                    + if list.table { 0. } else { 8. };
                if h > 0. && list.heights.get(&id) != Some(&h) {
                    list.heights.insert(id,h);
                    dirty = true;
                }
            }
            if dirty { list.measure(); }
            for i in start..end {
                let node: &HtmlElement = list.nodes[&list.ids[i]].unchecked_ref();
                // Cards flow together so a wrap during sidebar animation moves
                // neighbours even before ResizeObserver updates the virtual range.
                let offset = list.offsets[if list.table { i } else { start }];
                node.style().set_property("translate",&format!("0 {offset}px"))?;
                node.set_attribute("data-index",&i.to_string())?;
                node.toggle_attribute_with_force("data-even",i % 2 == 0)?;
            }
            if !dirty { break; }
        }
        // Mark the visible rows only, never the virtual overscan buffer.
        if !list.table && logs.cfg.animation.unwrap_or(true) {
            let y = list.offsets[anchor] + within;
            for i in anchor..list.ids.len() {
                if list.offsets[i] >= y + viewport { break; }
                let id = list.ids[i];
                if list.offsets[i+1] - 8. > y && list.nodes.contains_key(&id) && list.entered.insert(id) {
                    list.nodes[&id].set_attribute("data-enter","")?;
                }
            }
        }
        self.rows.style().set_property("height",&format!("{}px",list.offsets.last().unwrap()))?;
        let desired = list.offsets[anchor] + within;
        let target = if bottom {
            self.scroll.scroll_height() - self.scroll.client_height()
        } else { desired.round() as i32 };
        if self.scroll.scroll_top() != target { self.scroll.set_scroll_top(target); }
        list.last_top = self.scroll.scroll_top();
        list.pinned_bottom = bottom;
        list.rounding = if !bottom && list.last_top == target { desired - target as f64 } else { 0. };
        Ok(())
    }

    fn row(&self, row: &Row, table: bool, marks: &[RegExp]) -> Result<Element> {
        let el = self.doc.create_element("div")?;
        el.set_class_name(if table {"log-tr"} else {"log-item"});
        el.set_attribute("data-seq",&row.seq.to_string())?;
        el.set_attribute("data-level",row.level)?;
        let seq = if table { row.seq.to_string() } else { format!("{:02}",row.seq) };
        let fields = if table {
            el.set_attribute("role","row")?;
            [("seq",seq.as_str()),("time",&row.time),("type",row.level),("body",&row.body)]
        } else {
            [("seq",seq.as_str()),("type",row.level),("time",&row.time),("body",&row.body)]
        };
        for (name,text) in fields {
            let cell = self.doc.create_element("span")?;
            cell.set_class_name(name);
            if table {
                cell.set_attribute("role","cell")?;
                cell.set_attribute("data-cell",name)?;
                cell.set_attribute("title",text)?;
            } else if name == "seq" {
                cell.set_attribute("style",&format!("min-width:{}em",(text.len()+1) as f64 * 0.62))?;
            }
            // Keep the level label's type scale separate from the table cell.
            let label = if table && name == "type" {
                let label = self.doc.create_element("span")?;
                cell.append_child(&label)?;
                label
            } else { cell.clone() };
            if marks.is_empty() || name == "seq" { label.set_text_content(Some(text)); }
            else { highlight(&self.doc,&label,text,marks)?; }
            el.append_child(&cell)?;
        }
        Ok(el)
    }
}

fn highlight(doc: &Document, parent: &Element, text: &str, patterns: &[RegExp]) -> Result {
    let mut spans = Vec::new();
    let value = JsString::from(text);
    for re in patterns {
        re.set_last_index(0);
        // matchAll advances zero-width matches by one UTF-16 unit without
        // crossing the WASM boundary with the entire line for every match.
        for entry in value.match_all(re) {
            let found = entry?;
            let start = Reflect::get(&found, &"index".into())?.as_f64().unwrap_or_default() as u32;
            let size = Reflect::get_u32(&found,0)?.unchecked_into::<JsString>().length();
            if size > 0 { spans.push((start,start+size)); }
        }
    }
    spans.sort_unstable();
    let mut pos = 0;
    let mut iter = spans.into_iter().peekable();
    while let Some((from,mut to)) = iter.next() {
        while let Some(&(_,next)) = iter.peek().filter(|&&(start,_)| start <= to) {
            to = to.max(next);
            iter.next();
        }
        if from > pos { append_slice(doc,parent,&value,pos,from)?; }
        let mark = doc.create_element("mark")?;
        append_slice(doc,&mark,&value,from,to)?;
        parent.append_child(&mark)?;
        pos = to;
    }
    if pos < value.length() { append_slice(doc,parent,&value,pos,value.length())?; }
    Ok(())
}

fn append_slice(doc: &Document, parent: &Element, value: &JsString, start: u32, end: u32) -> Result {
    let node = doc.create_text_node("");
    Reflect::set(&node,&"data".into(),&value.slice(start,end))?;
    parent.append_child(&node)?;
    Ok(())
}
