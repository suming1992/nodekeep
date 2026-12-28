use crate::{chart::Chart, session::{Phase, Session}, settings::{self, Import, Language, Preferences, Theme}, view::{self, Route}};
use std::{cell::{Cell, RefCell}, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use web_sys::{Document, Element, Event, EventTarget, HtmlElement, HtmlInputElement, HtmlSelectElement, PageTransitionEvent, Storage, StorageEvent, Window};

// Browser-relative milliseconds for elapsed time only. Display and export use local Date.
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    pub fn monotonic_ms() -> f64;
}

pub struct Listener {
    target: EventTarget,
    name: &'static str,
    capture:bool,
    callback: Closure<dyn FnMut(Event)>,
}

impl Listener {
    pub fn new(target: &EventTarget, name: &'static str, handler: impl FnMut(Event) + 'static) -> Result<Self, JsValue> {
        let callback = Closure::new(handler);
        target.add_event_listener_with_callback(name, callback.as_ref().unchecked_ref())?;
        Ok(Self { target: target.clone(), name, callback, capture:false })
    }
    pub fn capture(target:&EventTarget,name:&'static str,handler:impl FnMut(Event)+'static)->Result<Self,JsValue>{
        let callback=Closure::new(handler);
        target.add_event_listener_with_callback_and_bool(name,callback.as_ref().unchecked_ref(),true)?;
        Ok(Self{target:target.clone(),name,callback,capture:true})
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback_and_bool(self.name, self.callback.as_ref().unchecked_ref(),self.capture);
    }
}

struct Page {
    proxies: Option<Rc<crate::proxy_page::Page>>,
    connections: Option<Rc<crate::connection_page::Page>>,
    logs: Option<Rc<crate::log_page::LogPage>>,
    chart: Option<Chart>,
    _release: Box<dyn FnOnce()>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.proxies.take();
        self.connections.take();
        self.logs.take();
        self.chart.take();
        // The unmount handle captured by the closure is dropped after the chart.
    }
}

#[derive(Clone, Copy)]
enum FeedbackLifetime {
    Persistent,
    Page,
    Until(f64),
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
    feedback_lifetime: Cell<FeedbackLifetime>,
    listeners: Vec<Listener>,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some((timer, _)) = self.timer.take() { self.window.clear_interval_with_handle(timer); }
        self.session.borrow_mut().stop();
    }
}

pub fn publish_logs(tail: bool) {
    APP.with(|slot| {
        let slot = slot.borrow();
        let Some(app) = slot.as_ref() else { return; };
        let app = app.borrow();
        {
            let mut session = app.session.borrow_mut();
            let logs = &mut session.data.logs;
            if tail { logs.on_timeout(); }
            logs.arm();
        }
        if let Some(page) = app.page.as_ref().and_then(|page| page.logs.as_ref()) {
            let _ = page.refresh();
        }
    });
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
        else { "NodeKeep stopped working. In-memory logs may be lost. Reload or return to the Vue version." });
    if let Some(recovery) = document.get_element_by_id("recovery") { let _ = recovery.set_attribute("data-failure", "runtime"); }
}

impl App {
    fn apply_preferences(&self) {
        if let Some(root) = self.document.document_element() {
            let _ = root.set_attribute("lang", self.prefs.language.code());
            let _ = root.set_attribute("data-theme", self.prefs.theme.value());
        }
    }

    // Rust owns its overrides. Never write into the inherited Vue namespace.
    fn flag(&self, name: &str, default: bool) -> bool {
        let Some(storage) = &self.storage else { return default };
        let read = |prefix: &str| storage.get_item(&format!("{prefix}config/{name}")).ok().flatten();
        read("nodekeep-rust-b/").or_else(|| read("nodekeep-beta/"))
            .or_else(|| if storage.get_item("nodekeep-beta/reset").ok().flatten().is_none() { read("") } else { None })
            .and_then(|v| v.parse().ok()).unwrap_or(default)
    }

    fn navigation(&self, route: Route) -> Result<(), JsValue> {
        let doc = &self.document;
        let lang = self.prefs.language;
        let split = self.flag("split-overview-page", false);
        let collapsed = self.flag("is-sidebar-collapsed", true);
        element(doc,"rail")?.toggle_attribute_with_force("data-expanded", !collapsed)?;
        let toggle = element(doc,"sidebar-toggle")?;
        toggle.set_attribute("aria-expanded", if collapsed {"false"} else {"true"})?;
        toggle.set_attribute("aria-label", if collapsed {lang.text("Expand sidebar","展开侧栏")} else {lang.text("Collapse sidebar","收起侧栏")})?;
        set_text(doc,"manage-label",lang.text("Manage backends","管理后端"));
        if let Some(button) = doc.get_element_by_id("split-overview") {
            button.set_attribute("aria-pressed", if split {"true"} else {"false"})?;
        }
        let nav = element(doc,"primary-nav")?.dyn_into::<HtmlElement>()?;
        nav.style().set_property("--count",if split {"5"} else {"4"})?;
        let mut active = None;
        for (i,(target,_)) in view::NAV.into_iter().enumerate() {
            let link = nav.query_selector(&format!("a[href='#{}']",target.path()))?.ok_or("Missing route")?;
            let hidden = !split && target == Route::Overview;
            link.toggle_attribute_with_force("hidden",hidden)?;
            let label = target.title(lang);
            link.set_attribute("aria-label",label)?;
            if let Some(span) = link.query_selector("span")? { span.set_text_content(Some(label)); }
            if route == target && !hidden {
                link.set_attribute("aria-current","page")?;
                active = Some(i - usize::from(!split));
            } else { link.remove_attribute("aria-current")?; }
        }
        element(doc,"nav-slider")?.toggle_attribute_with_force("hidden",active.is_none())?;
        nav.style().set_property("--active",&active.unwrap_or_default().to_string())
    }

    fn target(&self) -> Result<Route, JsValue> {
        let hash = self.window.location().hash()?;
        let body = hash.strip_prefix('#').unwrap_or_default();
        let (path, query) = body.split_once('?').map_or((body, None), |(p, q)| (p, Some(q)));
        let matched = Route::ALL.into_iter().find(|route| path.trim_end_matches('/').eq_ignore_ascii_case(route.path()));
        let route = match matched.unwrap_or(Route::Proxies) {
            Route::Setup => Route::Setup,
            _ if self.prefs.active_backend().is_none() => Route::Setup,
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
        if self.route != Some(route) && !matches!(self.feedback_lifetime.get(), FeedbackLifetime::Persistent) {
            self.feedback("", "");
        }
        self.page.take();
        self.route = Some(route);
        self.displayed = None;
        let name = self.prefs.active_backend().map(|b| {
            b.label.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| b.endpoint.split_once("://").map_or(&b.endpoint, |v| v.1))
        }).unwrap_or("NodeKeep");
        self.document.set_title(&format!("{} | {}", name, route.title(self.prefs.language)));
        set_text(&self.document,"backend-name",name);
        set_text(&self.document,"current-backend",name);
        let vue_path = element(&self.document,"vue-return")?.get_attribute("href").ok_or("Missing Vue return path")?;
        self.root.set_scroll_top(0);
        let prefs = self.prefs.clone();
        let release = self.document.document_element().and_then(|root| root.get_attribute("data-release"))
            .ok_or("Missing release fingerprint")?;
        let logo = format!("./assets/{release}/icons/icon.svg");
        let handle = leptos::mount::mount_to(self.root.clone(), move || view::page(route, &prefs, logo, vue_path));
        self.navigation(route)?;
        self.phase = None;
        if route == Route::Setup {
            self.setup_options(self.prefs.active_id.as_deref().unwrap_or_default())?;
            self.setup_fields()?;
        }
        let chart = if route == Route::Overview {
            match Chart::mount(&self.window, &self.document, &self.root, self.session.clone(), self.prefs.language) {
                Ok(chart) => Some(chart),
                Err(_) => {
                    set_text(&self.document, "traffic-reading", self.prefs.language.text("Canvas 2D is unavailable", "浏览器不支持 Canvas 2D"));
                    None
                }
            }
        } else { None };
        let logs = if route == Route::Logs {
            Some(crate::log_page::LogPage::mount(&self.document, self.session.clone(), self.prefs.language, self.storage.clone())?)
        } else { None };
        crate::color_icon::load();
        let proxies = if route==Route::Proxies {
            Some(crate::proxy_page::Page::mount(&self.document,self.session.clone(),self.prefs.language)?)
        }else{None};
        let connections = if route == Route::Connections {
            Some(crate::connection_page::Page::mount(&self.document, &self.prefs.backends, self.session.clone(), self.prefs.language, self.storage.clone())?)
        } else { None };
        self.page = Some(Page { proxies, connections, logs, chart, _release: Box::new(move || drop(handle)) });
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
                else { lang.text("Retry", "重试") });
            let rail = element(&self.document,"rail")?;
            rail.set_attribute("data-phase",status)?;
            let name = element(&self.document,"backend-name")?.text_content().unwrap_or_default();
            element(&self.document,"backend-toggle")?.set_attribute("aria-label",&format!("{name} · {label}"))?;
        }
        let warning = element(&self.document, "log-warning")?;
        if session.log_retry.streak != 0 {
            let message = lang.text("Log data too large. Reading stopped.", "日志数据过大，已停止读取");
            if element(&self.document, "log-error")?.text_content().as_deref() != Some(message) {
                set_text(&self.document, "log-error", message);
                set_text(&self.document, "retry-logs", lang.text("Retry", "重试"));
            }
            warning.remove_attribute("hidden")?;
        } else if !warning.has_attribute("hidden") {
            warning.set_attribute("hidden", "")?;
        }
        drop(session);
        if let Some(page)=&self.page {
            if let Some(logs)=&page.logs {return logs.refresh()}
            if let Some(p)=&page.proxies {return p.refresh(false)}
            if let Some(c)=&page.connections {return c.refresh()}
        }
        Ok(())
    }

    fn backend_selector(&self) -> Result<HtmlSelectElement, JsValue> {
        Ok(element(&self.document, "backend-selector")?.dyn_into()?)
    }

    fn setup_options(&self, selection: &str) -> Result<(), JsValue> {
        let selector = self.backend_selector()?;
        selector.set_text_content(None);
        let empty = self.document.create_element("option")?;
        empty.set_attribute("value", "")?;
        empty.set_text_content(Some(self.prefs.language.text("New backend", "新增后端")));
        selector.append_child(&empty)?;
        for backend in &self.prefs.backends {
            let option = self.document.create_element("option")?;
            option.set_attribute("value", &backend.id)?;
            option.set_text_content(Some(backend.label.as_deref().unwrap_or(&backend.endpoint)));
            selector.append_child(&option)?;
        }
        selector.set_value(selection);
        self.setup_buttons(selection)
    }

    fn setup_buttons(&self, selection: &str) -> Result<(), JsValue> {
        let backend = self.prefs.backend(selection);
        let saved = backend.is_some_and(|backend| !backend.password.is_empty());
        element(&self.document, "clear-password")?.toggle_attribute_with_force("hidden", !saved)?;
        element(&self.document, "delete-backend")?.toggle_attribute_with_force("hidden", backend.is_none())?;
        let placeholder = if saved { self.prefs.language.text("Blank keeps the saved token", "留空保留已保存的令牌") } else { "" };
        element(&self.document, "token")?.set_attribute("placeholder", placeholder)?;
        Ok(())
    }

    fn setup_fields(&self) -> Result<(), JsValue> {
        let selection = self.backend_selector()?.value();
        let backend = self.prefs.backend(&selection);
        let endpoint = element(&self.document, "endpoint")?.dyn_into::<HtmlInputElement>()?;
        endpoint.set_value(backend.map_or("", |backend| backend.endpoint.as_str()));
        element(&self.document, "token")?.dyn_into::<HtmlInputElement>()?.set_value("");
        if backend.is_some_and(|backend| settings::endpoint(&backend.endpoint).is_none()) {
            self.feedback("The saved backend address is invalid. Edit it before connecting.", "已保存的后端地址无效，请修改后再连接。");
        } else {
            self.feedback("", "");
        }
        self.setup_buttons(&selection)
    }

    fn change_connection(&mut self, backend: Option<settings::Backend>) {
        if let Some(backend) = backend {
            self.session.borrow_mut().configure(backend);
            Session::tick(&self.session, &self.window);
        } else {
            self.session.borrow_mut().forget();
        }
        self.phase = None;
        self.displayed = None;
        self.login_navigation = false;
    }

    fn remember_passwords(&self, prefs: &Preferences) {
        self.session.borrow_mut().data.logs.remember(prefs.backends.iter().map(|b| b.password.as_str()));
    }

    fn adopt_preferences(&mut self, next: Preferences) {
        self.remember_passwords(&next);
        if self.prefs.active_backend() != next.active_backend() {
            self.change_connection(next.active_backend().cloned());
        }
        self.prefs = next;
    }

    fn submit(&mut self) -> Result<(), JsValue> {
        let selected = self.backend_selector()?.value();
        let address = element(&self.document, "endpoint")?.dyn_into::<HtmlInputElement>()?.value();
        let password = element(&self.document, "token")?.dyn_into::<HtmlInputElement>()?.value();
        let Some(address) = settings::endpoint(&address).filter(|_| settings::valid_password(&password)) else {
            self.feedback("Enter a valid HTTP or HTTPS sing-box URL and token", "请检查 HTTP 或 HTTPS 的 sing-box 地址与令牌");
            return Ok(());
        };
        let mut next = Preferences::load(&self.window, self.storage.as_ref());
        let id = if selected.is_empty() {
            next.add_backend(address, password)
        } else {
            let Some(backend) = next.backends.iter_mut().find(|item| item.id == selected) else {
                self.adopt_preferences(next);
                self.navigate(true)?;
                self.feedback("Backend no longer exists", "该后端已删除");
                return Ok(());
            };
            // A blank field may reuse a saved token only for the original address.
            if !password.is_empty() || backend.endpoint != address { backend.password = password; }
            backend.endpoint = address;
            selected
        };
        next.active_id = Some(id.clone());
        if next.save(self.storage.as_ref()).is_err() {
            self.feedback("Settings could not be saved", "设置保存失败");
            return Ok(());
        }
        self.remember_passwords(&next);
        self.change_connection(next.active_backend().cloned());
        self.prefs = next;
        self.login_navigation = true;
        // Keep an entered token in the masked field while the attempt can still fail.
        self.setup_options(&id)?;
        self.feedback("", "");
        self.refresh()
    }

    fn feedback(&self, english: &'static str, chinese: &'static str) {
        self.feedback_lifetime.set(FeedbackLifetime::Persistent);
        set_text(&self.document, "feedback", self.prefs.language.text(english, chinese));
    }

    fn success(&self, english: &'static str, chinese: &'static str) {
        self.feedback(english, chinese);
        self.feedback_lifetime.set(FeedbackLifetime::Until(monotonic_ms() + 2000.));
    }

    fn import_notice(&self, english: &'static str, chinese: &'static str) {
        self.feedback(english, chinese);
        self.feedback_lifetime.set(FeedbackLifetime::Page);
    }

    fn report_skipped(&self, applied: bool, skipped: u32) {
        let message = match (self.prefs.language, applied) {
            (Language::English, true) => format!("Imported supported settings. Invalid values skipped: {skipped}."),
            (Language::English, false) => format!("No supported settings found. Invalid values skipped: {skipped}."),
            (Language::Chinese, true) => format!("已导入支持的设置，跳过 {skipped} 个无效值。"),
            (Language::Chinese, false) => format!("未找到可导入的设置，跳过 {skipped} 个无效值。"),
        };
        self.feedback_lifetime.set(FeedbackLifetime::Page);
        set_text(&self.document, "feedback", &message);
    }

    fn action(&mut self, action: &str) -> Result<(), JsValue> {
        match action {
            "sidebar" | "split" => {
                let (name, default) = if action == "sidebar" { ("is-sidebar-collapsed",true) } else { ("split-overview-page",false) };
                let value = !self.flag(name,default);
                if !self.storage.as_ref().is_some_and(|s| s.set_item(&format!("nodekeep-rust-b/config/{name}"),&value.to_string()).is_ok()) {
                    self.feedback("Settings could not be saved","设置保存失败");
                }
                if let Some(route) = self.route { self.navigation(route)?; }
            }
            "retry-logs" => {
                self.session.borrow_mut().retry_logs();
                self.refresh()?;
            }
            "session" => {
                if self.session.borrow().wanted {
                    self.session.borrow_mut().stop();
                    self.login_navigation = false;
                    self.refresh()?;
                } else if let Some(backend) = self.prefs.active_backend().cloned() {
                    self.change_connection(Some(backend));
                    self.refresh()?;
                } else { self.window.location().set_hash("/setup")?; }
            }
            "import" => {
                let mut next = Preferences::load(&self.window, self.storage.as_ref());
                let imported = self.storage.as_ref().ok_or(()).and_then(|storage| {
                    let prefs = next.import(storage)?;
                    // Preferences can already be saved if importing log options fails.
                    self.remember_passwords(&next);
                    let logs = crate::log_settings::Options::import(storage)?;
                    if matches!(logs, Import::Applied { .. }) { self.reload_logs(); }
                    let mut skipped = 0;
                    let mut applied = false;
                    let mut previous = false;
                    for result in [prefs, logs] {
                        match result {
                            Import::Applied { skipped: n } => { applied = true; skipped += n; }
                            Import::NoSupportedValues { skipped: n } => skipped += n,
                            Import::AlreadyImported => previous = true,
                        }
                    }
                    Ok(if applied { Import::Applied { skipped } }
                        else if previous && skipped == 0 { Import::AlreadyImported }
                        else { Import::NoSupportedValues { skipped } })
                });
                match imported {
                    Ok(Import::Applied { skipped }) => {
                        self.adopt_preferences(next);
                        self.apply_preferences();
                        self.phase = None;
                        self.navigate(true)?;
                        if skipped == 0 { self.success("Settings imported", "已导入设置"); }
                        else { self.report_skipped(true, skipped); }
                    }
                    Ok(Import::NoSupportedValues { skipped }) if skipped > 0 => self.report_skipped(false, skipped),
                    Ok(Import::NoSupportedValues { .. }) => self.import_notice("No supported settings found", "未找到可导入的设置"),
                    Ok(Import::AlreadyImported) => self.import_notice("Settings already imported", "已经导入过设置"),
                    Err(()) => self.feedback("Settings could not be imported", "设置导入失败"),
                }
            }
            "clear-password" | "delete-backend" => {
                let id = self.backend_selector()?.value();
                let mut next = Preferences::load(&self.window, self.storage.as_ref());
                if let Some(backend) = next.backends.iter_mut().find(|item| item.id == id) {
                    if action == "clear-password" { backend.password = String::new(); }
                    else { next.remove_backend(&id); }
                    if next.save(self.storage.as_ref()).is_err() {
                        self.feedback("Settings could not be saved", "设置保存失败");
                        return Ok(());
                    }
                    self.adopt_preferences(next);
                    let selection = if self.prefs.backend(&id).is_some() { &id }
                        else { self.prefs.active_id.as_deref().unwrap_or_default() };
                    self.setup_options(selection)?;
                    self.setup_fields()?;
                    self.refresh()?;
                    if action == "clear-password" { self.success("Saved token cleared", "已清空保存的令牌"); }
                    else { self.success("Backend deleted", "已删除后端"); }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn settings_changed(&mut self, select: &HtmlSelectElement) -> Result<(), JsValue> {
        let mut next = Preferences::load(&self.window, self.storage.as_ref());
        match select.id().as_str() {
            "backend-selector" => return self.setup_fields(),
            "language" => next.language = if select.value() == "zh-CN" { Language::Chinese } else { Language::English },
            "theme" => if let Some(theme) = Theme::parse(&select.value()) { next.theme = theme; },
            _ => return Ok(()),
        }
        let saved = next.save(self.storage.as_ref()).is_ok();
        if saved { self.adopt_preferences(next); }
        self.apply_preferences();
        self.phase = None;
        self.navigate(true)?;
        if saved {
            self.success("Settings saved", "设置已保存");
        } else { self.feedback("Settings could not be saved", "设置保存失败"); }
        Ok(())
    }

    fn reload_logs(&self) {
        let cfg = crate::log_settings::Options::load(self.storage.as_ref());
        let mut session = self.session.borrow_mut();
        let changed = session.data.logs.cfg.level() != cfg.level();
        session.data.logs.configure(cfg, self.prefs.active_id.as_deref().unwrap_or_default());
        if changed && session.wanted { session.change_level(); }
    }

    fn reload_preferences(&mut self, external: bool) -> Result<(), JsValue> {
        let next = Preferences::load(&self.window, self.storage.as_ref());
        // An external replacement of the same active record has its own
        // identity. Display preferences and local retries keep that identity.
        if external && self.prefs.active_backend().is_some()
            && self.prefs.active_backend() == next.active_backend()
            && self.prefs.backends == next.backends
            && self.prefs.language == next.language && self.prefs.theme == next.theme {
            self.session.borrow_mut().forget();
            self.change_connection(next.active_backend().cloned());
        }
        self.adopt_preferences(next);
        self.apply_preferences();
        self.phase = None;
        self.navigate(true)
    }

    fn tick(&mut self) -> Result<(), JsValue> {
        if matches!(self.feedback_lifetime.get(), FeedbackLifetime::Until(end) if monotonic_ms() >= end) {
            self.feedback("", "");
        }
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
    leptos::mount::mount_to(host.clone(), view::shell).forget();
    let messages=doc.create_element("div")?;
    messages.set_id("ui-messages");
    messages.set_attribute("popover","manual")?;
    messages.set_attribute("role","status")?;
    host.append_child(&messages)?;
    element(&doc, "backend-toggle")?.set_attribute("popovertarget", "backend-menu")?;
    element(&doc, "backend-menu")?.set_attribute("popover", "auto")?;
    let root = element(&doc, "page")?.dyn_into::<HtmlElement>()?;
    let storage = window.local_storage().ok().flatten();
    let prefs = Preferences::load(&window, storage.as_ref());
    let app = Rc::new(RefCell::new(App {
        window: window.clone(), document: doc.clone(), root, prefs, storage,
        session: Rc::new(RefCell::new(Session::default())), route: None, page: None,
        displayed: None, phase: None, login_navigation: false, feedback_lifetime: Cell::new(FeedbackLifetime::Persistent), listeners: Vec::new(), timer: None,
    }));
    let weak = Rc::downgrade(&app);
    let hash = Listener::new(&window, "hashchange", move |_| {
        if let Some(app) = weak.upgrade() { guarded(&app, |state| state.navigate(false)); }
    })?;
    let weak = Rc::downgrade(&app);
    let click = Listener::new(&host, "click", move |event| {
        if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && let Ok(Some(menu)) = target.closest("#backend-menu")
            && target.closest("a").ok().flatten().is_some()
            && let Some(menu) = menu.dyn_ref::<HtmlElement>() {
            let _ = menu.hide_popover();
        }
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
    let storage = Listener::new(&window, "storage", move |event| {
        let event: StorageEvent = event.unchecked_into();
        if event.key().is_some_and(|key| key.ends_with("config/is-sidebar-collapsed") || key.ends_with("config/split-overview-page"))
            && let Some(app) = weak.upgrade() {
            let app = app.borrow();
            if let Some(route) = app.route { let _ = app.navigation(route); }
        }
        if event.key().is_none_or(|key| key == crate::log_settings::KEY) && let Some(app) = weak.upgrade() {
            let app = app.borrow();
            app.reload_logs();
            if let Some(page) = app.page.as_ref().and_then(|p| p.logs.as_ref()) { let _ = page.sync_settings(); }
        }
        if event.key().is_none_or(|key| key == settings::KEY) && let Some(app) = weak.upgrade() {
            guarded(&app, |app| app.reload_preferences(true));
        }
    })?;
    let weak = Rc::downgrade(&app);
    let visible = Listener::new(&doc, "visibilitychange", move |_| {
        if let Some(app) = weak.upgrade() {
            let app = app.borrow();
            if !app.document.hidden() { Session::foreground(&app.session, app.window.clone()); }
        }
    })?;
    let weak = Rc::downgrade(&app);
    let hide = Listener::new(&window, "pagehide", move |_| {
        if let Some(app) = weak.upgrade() { app.borrow_mut().change_connection(None); }
    })?;
    let weak = Rc::downgrade(&app);
    let show = Listener::new(&window, "pageshow", move |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() && let Some(app) = weak.upgrade() {
            guarded(&app, |app| {
                app.reload_preferences(false)?;
                // Reload may already have started a changed backend.
                if app.session.borrow().phase == Phase::Idle {
                    app.change_connection(app.prefs.active_backend().cloned());
                }
                app.refresh()
            });
        }
    })?;
    let weak = Rc::downgrade(&app);
    let tick = Closure::<dyn FnMut()>::new(move || {
        if let Some(app) = weak.upgrade() { guarded(&app, App::tick); }
    });
    let timer = window.set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 250)?;
    {
        let mut app = app.borrow_mut();
        app.listeners.extend([hash, click, change, submit, storage, visible, hide, show]);
        if let Some(media)=window.match_media("(prefers-color-scheme: dark)")?{
            app.listeners.push(Listener::new(&media,"change",|event|{
                if let Some(target)=event.target(){
                    crate::color_icon::system_theme(target.unchecked_ref::<web_sys::MediaQueryList>().matches());
                }
            })?);
        }
        app.timer = Some((timer, tick));
        let backend = app.prefs.active_backend().cloned();
        app.remember_passwords(&app.prefs);
        app.reload_logs();
        app.change_connection(backend);
        app.apply_preferences();
        app.navigate(true)?;
    }
    host.set_attribute("data-running", "")?;
    for name in ["click","animationend"] {
        app.borrow_mut().listeners.push(Listener::new(&messages,name,move |e|{
            if let Some(el)=e.target().and_then(|v|v.dyn_into::<Element>().ok())
                && (name=="animationend" && e.unchecked_ref::<web_sys::AnimationEvent>().animation_name()=="ui-countdown"
                    || name=="click" && el.closest("button").ok().flatten().is_some())
                && let Ok(Some(item))=el.closest("[data-key]"){item.remove();}
        })?);
    }
    let failed=Closure::<dyn FnMut(Event)>::new(move |e:Event|{
        if let Some(el)=e.target().and_then(|v|v.dyn_into::<web_sys::HtmlImageElement>().ok())
            && el.class_name()=="ui-color-icon" {
            if let Some(url)=el.get_attribute("src"){crate::color_icon::failed(url);}
            let _=el.set_attribute("data-broken","");
        }
    });
    doc.add_event_listener_with_callback_and_bool("error",failed.as_ref().unchecked_ref(),true)?;
    failed.forget();
    APP.with(|slot| slot.replace(Some(app)));
    Ok(())
}

// Explicitly opt-in test adapter for request replay before the page is mounted.
#[cfg(feature="proxy-fixture")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub async fn proxy_fixture(op:String, group:String, name:String) -> Result<bool,JsValue> {
    let handle=APP.with(|slot|slot.borrow().as_ref().unwrap().borrow().session.clone());
    let generation=handle.borrow().proxy_epoch;
    match op.as_str() {
        "pause"=>{handle.borrow_mut().data.connections.toggle();Ok(true)},
        "select"=>crate::proxies::select(handle,generation,group,name).await.map_err(|_|"select".into()),
        "node"|"group"|"all"=>{
            use crate::proxies::{Test,measure};
            let key=match op.as_str(){"node"=>Test::Node(group,name),"group"=>Test::Group(group),_=>Test::All};
            measure(handle,generation,key).await.map(|v|v.is_some_and(|p|p.failed==0)).map_err(|_|"test".into())
        },
        _=>Err("unknown".into())
    }
}
