use crate::{chart::Chart, session::{Phase, Session}, settings::{self, Import, Language, Preferences, Theme}, view::{self, Route}};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use web_sys::{Document, Element, Event, EventTarget, HtmlElement, HtmlInputElement, HtmlSelectElement, Storage, Window};

pub struct Listener {
    target: EventTarget,
    name: &'static str,
    callback: Closure<dyn FnMut(Event)>,
}

impl Listener {
    pub fn new(target: &EventTarget, name: &'static str, handler: impl FnMut(Event) + 'static) -> Result<Self, JsValue> {
        let callback = Closure::new(handler);
        target.add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())?;
        Ok(Self { target: target.clone(), name, callback })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback(self.name, self.callback.as_ref().unchecked_ref());
    }
}

struct Page {
    chart: Option<Chart>,
    _release: Box<dyn FnOnce()>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.chart.take();
        // The unmount handle captured by the closure is dropped after the chart.
    }
}

struct App {
    window: Window,
    document: Document,
    root: HtmlElement,
    storage: Option<Storage>,
    prefs: Preferences,
    session: Rc<RefCell<Session>>,
    route: Option<Route>,
    page: Option<Page>,
    displayed: Option<u64>,
    phase: Option<Phase>,
    login_navigation: bool,
    listeners: Vec<Listener>,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some((timer, _)) = self.timer.take() { self.window.clear_interval_with_handle(timer); }
        self.session.borrow_mut().stop();
    }
}

thread_local! { static APP: RefCell<Option<Rc<RefCell<App>>>> = const { RefCell::new(None) }; }

fn element(doc: &Document, id: &str) -> Result<Element, JsValue> {
    doc.get_element_by_id(id).ok_or_else(|| format!("Missing element {id}").into())
}

fn set_text(doc: &Document, id: &str, value: &str) {
    if let Some(element) = doc.get_element_by_id(id) { element.set_text_content(Some(value)); }
}

fn runtime_failure() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else { return; };
    if let Some(app) = document.get_element_by_id("app") { let _ = app.set_attribute("hidden", ""); }
    if let Some(recovery) = document.get_element_by_id("recovery") { let _ = recovery.remove_attribute("hidden"); }
    let chinese = document.document_element().and_then(|root| root.get_attribute("lang")).is_some_and(|language| language.starts_with("zh"));
    set_text(&document, "recovery-message", if chinese { "NodeKeep 运行异常。可以重新加载或返回 Vue 版。" }
        else { "NodeKeep stopped working. Reload the page or return to the Vue version." });
    if let Some(recovery) = document.get_element_by_id("recovery") { let _ = recovery.set_attribute("data-failure", "runtime"); }
}

impl App {
    fn apply_preferences(&self) {
        if let Some(root) = self.document.document_element() {
            let _ = root.set_attribute("lang", self.prefs.language.code());
            let _ = root.set_attribute("data-theme", self.prefs.theme.value());
        }
        let links = self.document.query_selector_all("nav a[href^='#']").expect("static nav selector");
        for (index, route) in Route::ALL.into_iter().enumerate() {
            if let Some(link) = links.item(index as u32) { link.set_text_content(Some(route.title(self.prefs.language))); }
        }
        set_text(&self.document, "vue-nav", self.prefs.language.text("Return to Vue", "返回 Vue 版"));
    }

    fn target(&self) -> Result<Route, JsValue> {
        let hash = self.window.location().hash()?;
        let body = hash.strip_prefix('#').unwrap_or_default();
        let (path, query) = body.split_once('?').map_or((body, None), |(p, q)| (p, Some(q)));
        let matched = Route::ALL.into_iter().find(|route| path.trim_end_matches('/').eq_ignore_ascii_case(route.path()));
        let route = match matched.unwrap_or(Route::Proxies) {
            Route::Setup => Route::Setup,
            _ if self.prefs.endpoint.is_none() => Route::Setup,
            route => route,
        };
        if matched != Some(route) {
            let suffix = query.map_or(String::new(), |q| format!("?{q}"));
            self.window.history()?.replace_state_with_url(&JsValue::NULL, "", Some(&format!("#{}{suffix}", route.path())))?;
        }
        Ok(route)
    }

    fn navigate(&mut self, force: bool) -> Result<(), JsValue> {
        let route = self.target()?;
        if self.route == Some(route) && !force { return Ok(()); }
        self.page.take();
        self.route = Some(route);
        self.displayed = None;
        self.document.set_title(&format!("{} | NodeKeep", route.title(self.prefs.language)));
        let links = self.document.query_selector_all("nav a[href^='#']")?;
        for index in 0..links.length() {
            if let Some(link) = links.item(index).and_then(|node| node.dyn_into::<Element>().ok()) {
                if link.get_attribute("href") == Some(format!("#{}", route.path())) {
                    link.set_attribute("aria-current", "page")?;
                } else { link.remove_attribute("aria-current")?; }
            }
        }
        let prefs = self.prefs.clone();
        let handle = leptos::mount::mount_to(self.root.clone(), move || view::page(route, &prefs));
        let chart = if route == Route::Overview {
            match Chart::mount(&self.window, &self.document, &self.root, self.session.clone(), self.prefs.language) {
                Ok(chart) => Some(chart),
                Err(_) => {
                    set_text(&self.document, "traffic-reading", self.prefs.language.text("Canvas 2D is unavailable", "浏览器不支持 Canvas 2D"));
                    None
                }
            }
        } else { None };
        self.page = Some(Page { chart, _release: Box::new(move || drop(handle)) });
        self.refresh()
    }

    fn refresh(&mut self) -> Result<(), JsValue> {
        let session = self.session.borrow();
        let lang = self.prefs.language;
        if self.phase != Some(session.phase) {
            self.phase = Some(session.phase);
            let (status, label) = match session.phase {
                Phase::Idle => ("offline", lang.text("Disconnected", "已断开")),
                Phase::Connecting => ("connecting", lang.text("Connecting…", "正在连接…")),
                Phase::Online => ("online", lang.text("Connected", "已连接")),
                Phase::Retrying => ("retrying", lang.text("Connection interrupted. Retrying…", "连接中断，正在重连…")),
                Phase::Rejected => ("rejected", lang.text("Authentication failed", "认证失败")),
            };
            let indicator = element(&self.document, "connection-status")?;
            indicator.set_attribute("data-phase", status)?;
            indicator.set_text_content(Some(label));
            set_text(&self.document, "session-action", if session.wanted { lang.text("Disconnect", "断开") }
                else { lang.text("Connection settings", "连接设置") });
        }
        let data = &session.data;
        let Some(route) = self.route else { return Ok(()); };
        let rev = match route {
            Route::Proxies => data.revisions[0], Route::Connections => data.revisions[2], Route::Logs => data.revisions[3],
            _ => return Ok(()),
        };
        if self.displayed == Some(rev) { return Ok(()); }
        self.displayed = Some(rev);
        match route {
            Route::Proxies => {
                let list = element(&self.document, "groups")?;
                list.set_text_content(None);
                for group in &data.groups {
                    let row = self.document.create_element("li")?;
                    row.set_text_content(Some(&format!("{} · {}", group.tag, group.selected)));
                    list.append_child(&row)?;
                }
            }
            Route::Connections => {
                let list = element(&self.document, "connections")?;
                list.set_text_content(None);
                set_text(&self.document, "connection-count", &format!("{} · {}", lang.text("Active connections", "活动连接"), data.connections.len()));
                for connection in data.connections.values().take(100) {
                    let row = self.document.create_element("tr")?;
                    row.set_attribute("data-id", &connection.id)?;
                    let host = if connection.domain.is_empty() { &connection.destination } else { &connection.domain };
                    for value in [host.to_owned(), connection.upload.to_string(), connection.download.to_string()] {
                        let cell = self.document.create_element("td")?;
                        cell.set_text_content(Some(&value));
                        row.append_child(&cell)?;
                    }
                    list.append_child(&row)?;
                }
            }
            Route::Logs => {
                let list = element(&self.document, "log-rows")?;
                list.set_text_content(None);
                set_text(&self.document, "log-count", &format!("{} · {}", lang.text("Retained logs", "已保留日志"), data.logs.retained.len()));
                for log in data.logs.retained.iter().take(100) {
                    let row = self.document.create_element("li")?;
                    row.set_attribute("data-seq", &log.seq.to_string())?;
                    row.set_text_content(Some(&format!("{} {} {}", log.time, log.level, log.body)));
                    list.append_child(&row)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn submit(&mut self) -> Result<(), JsValue> {
        let endpoint = element(&self.document, "endpoint")?.dyn_into::<HtmlInputElement>()?;
        let token = element(&self.document, "token")?.dyn_into::<HtmlInputElement>()?;
        let password = token.value();
        token.set_value("");
        if let Some(endpoint) = settings::endpoint(&endpoint.value())
            && !password.chars().any(char::is_control)
        {
            self.prefs.endpoint = Some(endpoint.clone());
            let ok = self.prefs.save(self.storage.as_ref()).is_ok();
            self.session.borrow_mut().configure(endpoint, password);
            self.login_navigation = true;
            self.phase = None;
            self.displayed = None;
            self.feedback(if ok { "" } else { "Settings could not be saved" }, if ok { "" } else { "设置保存失败" });
            self.refresh()?;
        } else {
            self.feedback("Enter a valid HTTP or HTTPS sing-box URL and token", "请检查 HTTP 或 HTTPS 的 sing-box 地址与令牌");
        }
        Ok(())
    }

    fn feedback(&self, english: &'static str, chinese: &'static str) {
        set_text(&self.document, "feedback", self.prefs.language.text(english, chinese));
    }

    fn action(&mut self, action: &str) -> Result<(), JsValue> {
        match action {
            "session" => {
                if self.session.borrow().wanted {
                    self.session.borrow_mut().stop();
                    self.login_navigation = false;
                    self.refresh()?;
                } else { self.window.location().set_hash("/setup")?; }
            }
            "import" => {
                match self.storage.as_ref().ok_or(()).and_then(|s| self.prefs.import(s)) {
                    Ok(Import::Applied { skipped }) => {
                        self.apply_preferences();
                        self.phase = None;
                        self.navigate(true)?;
                        if skipped == 0 { self.feedback("Settings imported. Enter the token to connect.", "已导入设置。请输入令牌后连接。"); }
                        else { self.feedback("Imported supported settings. Invalid values were skipped.", "已导入支持的设置，跳过无效值。"); }
                    }
                    Ok(Import::NoSupportedValues { skipped }) if skipped > 0 => self.feedback("No supported values. Some stored values were invalid.", "没有可导入的值，部分旧设置无效。"),
                    Ok(Import::NoSupportedValues { .. }) => self.feedback("No supported settings found", "未找到可导入的设置"),
                    Ok(Import::AlreadyImported) => self.feedback("Settings already imported", "已经导入过设置"),
                    Err(()) => self.feedback("Settings could not be imported", "设置导入失败"),
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn settings_changed(&mut self, select: &HtmlSelectElement) -> Result<(), JsValue> {
        match select.id().as_str() {
            "language" => self.prefs.language = if select.value() == "zh-CN" { Language::Chinese } else { Language::English },
            "theme" => if let Some(theme) = Theme::parse(&select.value()) { self.prefs.theme = theme; },
            _ => return Ok(()),
        }
        let saved = self.prefs.save(self.storage.as_ref()).is_ok();
        self.apply_preferences();
        self.phase = None;
        self.navigate(true)?;
        if saved { self.feedback("Settings saved", "设置已保存"); }
        else { self.feedback("Settings could not be saved", "设置保存失败"); }
        Ok(())
    }

    fn tick(&mut self) -> Result<(), JsValue> {
        Session::tick(&self.session, &self.window);
        let phase = self.session.borrow().phase;
        if self.login_navigation && phase == Phase::Online {
            self.login_navigation = false;
            if self.route == Some(Route::Setup) {
                self.window.location().set_hash("/proxies")?;
            }
        }
        self.refresh()
    }
}

fn guarded(app: &Rc<RefCell<App>>, f: impl FnOnce(&mut App) -> Result<(), JsValue>) {
    if f(&mut app.borrow_mut()).is_err() { runtime_failure(); }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    std::panic::set_hook(Box::new(|_| runtime_failure()));
    let window = web_sys::window().ok_or("Missing window")?;
    let doc = window.document().ok_or("Missing document")?;
    let host = element(&doc, "app")?.dyn_into::<HtmlElement>()?;
    leptos::mount::mount_to(host.clone(), view::Shell).forget();
    let root = element(&doc, "page")?.dyn_into::<HtmlElement>()?;
    let storage = window.local_storage().ok().flatten();
    let prefs = Preferences::load(&window, storage.as_ref());
    let app = Rc::new(RefCell::new(App {
        window: window.clone(), document: doc.clone(), root, prefs, storage,
        session: Rc::new(RefCell::new(Session::default())), route: None, page: None,
        displayed: None, phase: None, login_navigation: false, listeners: Vec::new(), timer: None,
    }));
    let weak = Rc::downgrade(&app);
    let hash = Listener::new(&window, "hashchange", move |_| {
        if let Some(app) = weak.upgrade() { guarded(&app, |state| state.navigate(false)); }
    })?;
    let weak = Rc::downgrade(&app);
    let click = Listener::new(&host, "click", move |event| {
        let action = event.target().and_then(|target| target.dyn_into::<Element>().ok())
            .and_then(|target| target.closest("[data-action]").ok().flatten())
            .and_then(|target| target.get_attribute("data-action"));
        if let (Some(action), Some(app)) = (action, weak.upgrade()) { guarded(&app, |state| state.action(&action)); }
    })?;
    let weak = Rc::downgrade(&app);
    let change = Listener::new(&host, "change", move |event| {
        if let (Some(app), Some(select)) = (weak.upgrade(), event.target().and_then(|target| target.dyn_into::<HtmlSelectElement>().ok())) {
            guarded(&app, |state| state.settings_changed(&select));
        }
    })?;
    let weak = Rc::downgrade(&app);
    let submit = Listener::new(&host, "submit", move |event| {
        event.prevent_default();
        if let Some(app) = weak.upgrade() { guarded(&app, App::submit); }
    })?;
    let weak = Rc::downgrade(&app);
    let tick = Closure::<dyn FnMut()>::new(move || {
        if let Some(app) = weak.upgrade() { guarded(&app, App::tick); }
    });
    let timer = window.set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 250)?;
    {
        let mut app = app.borrow_mut();
        app.listeners.extend([hash, click, change, submit]);
        app.timer = Some((timer, tick));
        app.apply_preferences();
        app.navigate(true)?;
    }
    host.set_attribute("data-running", "")?;
    APP.with(|slot| slot.replace(Some(app)));
    Ok(())
}
