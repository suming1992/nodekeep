#[path="gestures.rs"] mod gestures;
#[path="settings_page.rs"] mod settings_page;
#[path="backend.rs"] mod backend;
#[path="overview.rs"] mod overview;
use crate::network::{Network, Display};
use crate::{ session::{Phase, Session}, settings::{self, Language, Preferences}, view::{self, Route}};
use std::{cell::{Cell, RefCell}, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
use web_sys::{Document, Element, Event, EventTarget, HtmlElement, HtmlSelectElement, PageTransitionEvent, Storage, StorageEvent, Window};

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

    _release: Box<dyn FnOnce()>,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.proxies.take();
        self.connections.take();
        self.logs.take();

    }
}

#[derive(Clone, Copy)]
enum FeedbackLifetime {
    Persistent,
    Page,
    Until(f64),
}

struct App {
    ov:overview::Dashboard,
    gestures:gestures::Gestures,
    label_all:bool,
    label_drag:Option<crate::controls::SortDrag>,
    st_controls:crate::controls::Controls,
    manager:backend::Manager,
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
    shown_network: Option<Display>,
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

pub fn publish_geo(){
    APP.with(|slot|{
        if let Some(app)=slot.borrow().as_ref()
            &&let Some(page)=app.borrow().page.as_ref().and_then(|p|p.connections.clone()){
            let _=page.refresh();
        }
    })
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
    set_text(&document, "recovery-message", if chinese { "NodeKeep 运行异常。可以重新加载。" }
        else { "NodeKeep stopped working. In-memory logs may be lost. Reload." });
    if let Some(recovery) = document.get_element_by_id("recovery") { let _ = recovery.set_attribute("data-failure", "runtime"); }
}

impl App {
    fn apply_preferences(&self) {
        if let Some(root) = self.document.document_element() {
            let _ = root.set_attribute("lang", self.prefs.language.code());
            let _ = root.set_attribute("data-theme", self.prefs.theme.value());
            let _ = self.appearance();
        }
    }

    // Rust owns its overrides. Never write into the inherited Vue namespace.
    fn flag(&self, name: &str, default: bool) -> bool {
        let Some(storage) = &self.storage else { return default };
        crate::migration::read(storage,&crate::migration::slot(name))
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
        self.stop_gestures();
        self.root.toggle_attribute_with_force("data-bounce",self.flag("scroll-animation-effect",true))?;
        self.root.toggle_attribute_with_force("data-no-pull",self.flag("disable-pull-to-refresh",true))?;
        if self.route == Some(route) && !force {
            if route==Route::Settings{self.root.set_scroll_top(0);return self.render_settings()}
            return Ok(())
        }
        self.label_drag.take();
        self.st_controls.dismiss();
        if self.route!=Some(route){element(&self.document,"skip-notice")?.set_attribute("hidden","")?;}
        if self.route != Some(route) && !matches!(self.feedback_lifetime.get(), FeedbackLifetime::Persistent) {
            self.feedback("", "");
        }
        if self.route==Some(Route::Setup)&&route!=Route::Setup&&self.session.borrow().profile.is_none(){
            self.change_connection(self.prefs.active_backend().cloned());
        }
        if let Some(previous)=self.route.filter(|v|*v!=route&&*v!=Route::Setup&&route!=Route::Setup){
            let index=|r|view::NAV.iter().position(|item|item.0==r).unwrap_or_default();
            let direction=self.root.get_attribute("data-swipe").unwrap_or_else(||if index(route)>index(previous){"next".into()}else{"prev".into()});
            self.root.remove_attribute("data-swipe")?;
            self.root.set_attribute("data-arrival",&direction)?;
        }else{self.root.remove_attribute("data-arrival")?}
        self.reset_manager();
        if let Some(tab)=self.document.get_element_by_id("cn-tab-all"){self.label_all=tab.get_attribute("aria-pressed").as_deref()==Some("true")}
        self.page.take();
        if self.route==Some(Route::Overview)&&route!=Route::Overview{crate::suffix::abort()}
        self.ov.revision=None;
        self.ov.reveal=false;
        self.route = Some(route);
        if route!=Route::Settings {
            let cards=crate::proxies::setting("overview-card-order").and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok());
            let visible=|name:&str| cards.as_ref().and_then(|v|v.as_array()).and_then(|v|v.iter().find(|c|c["card"]==name)).is_none_or(|c|c["visible"]!=false);
            crate::checks::show(route==Route::Overview,visible("NetworkCard"),visible("EarthGlobeCard"));
        }
        self.displayed = None;
        let name = self.prefs.active_backend().map(|b| {
            b.label.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| b.endpoint.split_once("://").map_or(&b.endpoint, |v| v.1))
        }).unwrap_or("NodeKeep");
        self.document.set_title(&format!("{} | {}", name, route.title(self.prefs.language)));
        set_text(&self.document,"backend-name",name);
        set_text(&self.document,"current-backend",name);
        self.root.set_scroll_top(0);
        let prefs = self.prefs.clone();
        let release = self.document.document_element().and_then(|root| root.get_attribute("data-release"))
            .ok_or("Missing release fingerprint")?;
        let logo = format!("./assets/{release}/icons/icon.svg");
        let handle = leptos::mount::mount_to(self.root.clone(), move || view::page(route, &prefs, logo));
        self.navigation(route)?;
        if route==Route::Settings{self.render_settings()?}
        self.phase = None;
        if route == Route::Setup {
            self.setup_config()?;
            self.setup()?;
        }
        let logs = if route == Route::Logs {
            Some(crate::log_page::LogPage::mount(&self.document, self.session.clone(), self.prefs.language, self.storage.clone())?)
        } else { None };
        crate::color_icon::load();
        let proxies = if route==Route::Proxies {
            Some(crate::proxy_page::Page::mount(&self.document,self.session.clone(),self.prefs.language)?)
        }else{None};
        let connections = if route == Route::Connections {
            Some(crate::connection_page::Page::mount(&self.document, self.session.clone(), self.prefs.language, self.storage.clone())?)
        } else { None };
        self.page = Some(Page { proxies, connections, logs, _release: Box::new(move || drop(handle)) });
        self.refresh()
    }

    fn refresh(&mut self) -> Result<(), JsValue> {
        let phase=self.session.borrow().phase;
        if self.phase!=Some(phase){self.phase_changed(phase)?}
        let session = self.session.borrow();
        let lang = self.prefs.language;
        let last = session.data.traffic_at;
        let display = crate::network::display(session.network,
            matches!(phase,Phase::Idle|Phase::Rejected),
            self.manager.connected && matches!(phase,Phase::Connecting|Phase::Retrying),
            session.data.offline_update, last.map(|ms|js_sys::Date::now() as i64-ms));
        if self.phase != Some(session.phase) || self.shown_network != Some(display) {
            self.shown_network = Some(display);
            self.phase = Some(session.phase);
            let (status, label) = match session.phase {
                Phase::Idle => ("offline", lang.text("Disconnected", "已断开")),
                Phase::Connecting => ("connecting", lang.text("Connecting…", "正在连接…")),
                Phase::Online => ("online", lang.text("Connected", "已连接")),
                Phase::Retrying if !self.manager.connected => ("offline",lang.text("Connection failed","连接失败")),
                Phase::Retrying => ("retrying", lang.text("Connection interrupted. Retrying…", "连接中断，正在重连…")),
                Phase::Rejected => ("rejected", lang.text("Authentication failed", "认证失败")),
            };
            let (status,label) = match display {
                Display::Normal => (status,label),
                Display::Silent => ("unknown",lang.text("Backend is not responding. Checking…","后端没有回应，正在确认…")),
                Display::Checking => ("unknown",lang.text("Network restored. Checking backend…","网络已恢复，正在确认后端…")),
                Display::Updating => ("unknown",lang.text("Network offline. Backend data still updating.","网络离线，后端数据仍在更新")),
                Display::Unreachable => ("retrying",lang.text("Network offline. Backend unreachable, retrying.","网络离线，后端连不上，正在重试")),
                _ => ("unknown",lang.text("Network offline. Backend status unknown.","网络离线，后端待确认")),
            };
            let mut text=label.to_owned();
            if matches!(display,Display::Stale|Display::Unreachable) && let Some(ms)=last {
                let d=js_sys::Date::new(&JsValue::from_f64(ms as f64));
                let now=js_sys::Date::new_0();
                text.push_str(lang.text(" Data as of ","。数据停在 "));
                if (d.get_full_year(),d.get_month(),d.get_date())!=(now.get_full_year(),now.get_month(),now.get_date()){
                    text.push_str(&format!("{:02}-{:02} ",d.get_month()+1,d.get_date()));
                }
                text.push_str(&format!("{:02}:{:02}:{:02}",d.get_hours(),d.get_minutes(),d.get_seconds()));
            }
            let indicator = element(&self.document, "connection-status")?;
            indicator.set_attribute("data-phase", status)?;
            if indicator.text_content().as_deref()!=Some(&text){indicator.set_text_content(Some(&text));}
            for (id,text) in [
                ("storage-text",lang.text("Can’t read or save settings. Back up, then allow or free up storage. Restoring may bring back deleted backends or old passwords; missing values use defaults. “Disconnect on selection” is off, even after restoring.",
                    "设置读不出或存不进去。请先备份，再允许存储或腾出空间。恢复可能带回已删的后端或旧密码，没有旧值的用默认值。“切换节点时自动断开连接”已停用，恢复后也是关的。")),
                ("storage-recover",lang.text("Restore and save","恢复并保存")),
                ("skip-text",lang.text("Invalid settings skipped:","已跳过无效设置")),
                ("skip-dismiss",lang.text("Close","关闭")),
            ]{set_text(&self.document,id,text);}
            set_text(&self.document, "session-action", if session.wanted { lang.text("Disconnect", "断开") }
                else { lang.text("Retry", "重试") });
            let rail = element(&self.document,"rail")?;
            rail.set_attribute("data-phase",if display==Display::Normal{status}else{"unknown"})?;
            let unknown=display!=Display::Normal;
            if let Some(dot)=self.document.query_selector("#px-back button i")? {
                dot.set_class_name(if unknown{"unknown"}else if phase==Phase::Online{"online"}else if phase==Phase::Connecting{"ui-spin"}else{"offline"});
            }
            let rows=self.document.query_selector_all(".be-row[aria-current=true]")?;
            for i in 0..rows.length(){
                let row=rows.item(i).unwrap().unchecked_into::<Element>();
                let online=!unknown&&phase==Phase::Online;
                row.set_attribute("data-phase",if unknown{"unknown"}else if online{"online"}else if phase==Phase::Connecting{"connecting"}else{"failed"})?;
                if let Some(ms)=row.query_selector("button>small")?{
                    ms.set_text_content(online.then(||format!("{:.0} ms",session.data.probe_ms)).as_deref());
                }
            }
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
        self.dashboard()?;
        if let Some(page)=&self.page {
            if let Some(logs)=&page.logs {return logs.refresh()}
            if let Some(p)=&page.proxies {return p.refresh(false)}
            if let Some(c)=&page.connections {return c.refresh()}
        }
        Ok(())
    }

    fn change_connection(&mut self, backend: Option<settings::Backend>) {
        self.manager.connected=false;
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
        if next.backends!=self.prefs.backends{crate::history::prune(&next.backends);}
        self.prefs = next;
    }

    fn feedback(&self, english: &'static str, chinese: &'static str) {
        self.feedback_lifetime.set(FeedbackLifetime::Persistent);
        set_text(&self.document, "feedback", self.prefs.language.text(english, chinese));
    }

    fn success(&self, english: &'static str, chinese: &'static str) {
        self.feedback(english, chinese);
        self.feedback_lifetime.set(FeedbackLifetime::Until(monotonic_ms() + 2000.));
    }

    fn storage_warning(&self,write_failed:bool)->Result<(),JsValue>{
        let warn=element(&self.document,"storage-warning")?;
        warn.toggle_attribute_with_force("hidden",!(crate::migration::unsafe_storage()||write_failed))?;
        Ok(())
    }
    fn action(&mut self, action: &str) -> Result<(), JsValue> {
        match action {
            op if op.starts_with("ov-")=>return self.ov_action(op),
            "dismiss-skip"=>element(&self.document,"skip-notice")?.set_attribute("hidden","")?,
            "recover-storage"=>{
                if self.storage.as_ref().is_some_and(|s|crate::migration::recover(s).is_ok()){
                    let old=self.prefs.clone();
                    self.storage_warning(false)?;self.reload_preferences(false)?;
                    let lang=self.prefs.language;
                    let mut message=lang.text("Settings restored. Missing values use defaults. “Disconnect on selection” is off. Turn it back on if you need it.","已恢复设置，缺的用默认值。“切换节点时自动断开连接”已关闭，需要时请重新打开。").to_owned();
                    let mut names=Vec::new();
                    for backend in &self.prefs.backends{
                        if old.backend(&backend.id).is_some(){continue}
                        let host=web_sys::Url::new(&backend.endpoint).map(|url|url.hostname()).unwrap_or_default();
                        let label=backend.label.as_deref().map(str::trim).filter(|name|!name.is_empty()&&!name.contains("://")
                            &&(host.is_empty()||!name.contains(&host))&&!self.prefs.backends.iter().any(|b|!b.password.is_empty()&&name.contains(&b.password)));
                        names.push(label.unwrap_or(lang.text("Unnamed backend","未命名后端")));
                    }
                    if !names.is_empty(){
                        message+=lang.text(" Restored backends: "," 恢复的后端为 ");
                        message+=&names.join(lang.text(", ","、"));
                    }
                    self.feedback_lifetime.set(FeedbackLifetime::Page);
                    set_text(&self.document,"feedback",&message);
                }else{self.feedback("Enable storage or free space first","请允许本地存储或清理空间后重试")}
            }
            "import-file"|"export-settings"|"import-url"|"reset-settings"|"save-import"=>{
                if self.storage.as_ref().is_none_or(|s|crate::transfer::action(&self.window,s,action).is_err()){self.feedback("Settings operation failed","设置操作失败")}
            }
            "sidebar" | "split" => {
                let (name, default) = if action == "sidebar" { ("is-sidebar-collapsed",true) } else { ("split-overview-page",false) };
                let value = !self.flag(name,default);
                if !self.storage.as_ref().is_some_and(|s| crate::migration::write(s,&format!("nodekeep-rust-b/config/{name}"),&value.to_string()).is_ok()) {
                    self.feedback("Settings could not be saved","设置保存失败");
                }
                if let Some(route) = self.route {
                    self.navigation(route)?;
                    if route==Route::Settings{self.render_settings()?}
                }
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
            name if name.starts_with("be-")=>return self.backend_action(name),
            _ => {}
        }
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
        crate::history::flush(&self.session.borrow().data.history,false);
        let phase = self.session.borrow().phase;
        if self.login_navigation && phase == Phase::Online {
            self.login_navigation = false;
            if self.route == Some(Route::Setup) {
                self.window.location().set_hash("/proxies")?;
            }
        }
        self.refresh_label_choices()?;
        self.refresh()
    }
}

fn guarded(app: &Rc<RefCell<App>>, f: impl FnOnce(&mut App) -> Result<(), JsValue>) {
    if f(&mut app.borrow_mut()).is_err() { runtime_failure(); }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    crate::assets::install()?;
    std::panic::set_hook(Box::new(|_| runtime_failure()));
    let window = web_sys::window().ok_or("Missing window")?;
    let doc = window.document().ok_or("Missing document")?;
    let resumed=crate::transfer::resumed(&window);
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
    if let Some(s)=&storage {let _=crate::migration::init(s);}
    let prefs = Preferences::load(&window, storage.as_ref());
    if storage.is_some()&&!crate::migration::unsafe_storage(){crate::history::prune(&prefs.backends);}
    let app = Rc::new(RefCell::new(App {
        gestures:Default::default(),
        label_all:false,
        label_drag:None,
        st_controls:Default::default(),
        ov:Default::default(),
        manager:backend::Manager::default(),
        window: window.clone(), document: doc.clone(), root, prefs, storage,
        session: Rc::new(RefCell::new(Session::default())), route: None, page: None,
        displayed: None, phase: None, shown_network: None, login_navigation: false, feedback_lifetime: Cell::new(FeedbackLifetime::Persistent), listeners: Vec::new(), timer: None,
    }));
    let weak = Rc::downgrade(&app);
    let hash = Listener::new(&window, "hashchange", move |_| {
        if let Some(app) = weak.upgrade() { guarded(&app, |state| state.navigate(false)); }
    })?;
    let weak = Rc::downgrade(&app);
    let click = Listener::new(&host, "click", move |event| {
        if let Some(button) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|target| target.closest("#st-refresh").ok().flatten()) {
            crate::offline::refresh(button);
            return;
        }
        if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok())
            && let Ok(Some(menu)) = target.closest("#backend-menu")
            && target.closest("a").ok().flatten().is_some()
            && let Some(menu) = menu.dyn_ref::<HtmlElement>() {
            let _ = menu.hide_popover();
        }
        let action = event.target().and_then(|target| target.dyn_into::<Element>().ok())
            .and_then(|target| target.closest("[data-action]").ok().flatten())
            .and_then(|target| {
                let op=target.get_attribute("data-action")?;
                if let Some(id)=target.get_attribute("data-backend"){
                    Some(format!("{}:{id}",op.rsplit_once('-')?.0))
                }else{Some(op)}
            });
        if let (Some(action), Some(app)) = (action, weak.upgrade()) { guarded(&app, |state| state.action(&action)); }
    })?;
    let weak = Rc::downgrade(&app);
    let change = Listener::new(&host, "change", move |event| {
        if event.target().and_then(|v|v.dyn_into::<Element>().ok()).is_some_and(|e|e.id()=="settings-file")&&let Some(app)=weak.upgrade(){guarded(&app,|a|a.action("import-file"));return}
    })?;
    let weak = Rc::downgrade(&app);
    let submit = Listener::new(&host, "submit", move |event| {
        event.prevent_default();
        if let Some(app) = weak.upgrade() { guarded(&app, |a|a.backend_action("be-submit")); }
    })?;
    let weak = Rc::downgrade(&app);
    let storage = Listener::new(&window, "storage", move |event| {
        let event: StorageEvent = event.unchecked_into();
        if event.key().is_none_or(|k|k==crate::migration::KEY)&&let Some(app)=weak.upgrade(){
            guarded(&app,|a|{
                let Some(storage)=&a.storage else{return Ok(())};
                let changed=crate::migration::reload(storage);
                let has=|k:&str|changed.iter().any(|v|v==k);
                a.storage_warning(false)?;
                if has(crate::migration::L){a.reload_logs();}
                if has(&crate::migration::slot("custom-css"))||has(&crate::migration::slot("css-enabled")){crate::transfer::apply(&a.window,storage)?}
                if changed.iter().any(|k|k.ends_with("-theme")||k.ends_with("-themes")||k.ends_with("/font")||k.ends_with("/emoji")||k.ends_with("-image")||k.ends_with("-intensity")||k.ends_with("-transparent")){a.appearance()?}
                if has(crate::migration::P){return a.reload_preferences(true)}
                if a.route==Some(Route::Settings)&&a.root.query_selector("dialog[open],input:focus")?.is_none(){a.render_settings()?}
                if let Some(page)=&a.page{
                    if has(crate::migration::L)&&let Some(logs)=&page.logs{logs.sync_settings()?}
                    if (has(crate::migration::C)||changed.iter().any(|k|k.ends_with("-database-url")))&&let Some(c)=&page.connections{c.sync_settings()?}
                    if changed.iter().any(|k|k.contains("/proxies-v1/"))&&let Some(p)=&page.proxies{p.sync_settings()?}
                }
                if let Some(route)=a.route&&changed.iter().any(|k|k.contains("/config/")){a.navigation(route)?}
                Ok(())
            });
        }
    })?;
    let weak = Rc::downgrade(&app);
    let visible = Listener::new(&doc, "visibilitychange", move |_| {
        if let Some(app) = weak.upgrade() {
            let app = app.borrow();
            app.session.borrow_mut().silence = Default::default();
            if app.document.hidden() { crate::history::flush(&app.session.borrow().data.history,true); } else { Session::foreground(&app.session, app.window.clone()); }
        }
    })?;
    let weak = Rc::downgrade(&app);
    let hide = Listener::new(&window, "pagehide", move |_| {
        if let Some(app) = weak.upgrade() { app.borrow_mut().change_connection(None); }
    })?;
    let weak = Rc::downgrade(&app);
    let show = Listener::new(&window, "pageshow", move |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() && let Some(app) = weak.upgrade() {
            crate::offline::restored();
            guarded(&app, |app| {
                if let Some(s)=&app.storage{crate::migration::reload(s);}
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
        let owner = app.clone();
        let mut app = app.borrow_mut();
        Session::network_changed(&app.session, &window, window.navigator().on_line());
        for (name, online) in [("offline", false), ("online", true)] {
            let weak = Rc::downgrade(&owner);
            app.listeners.push(Listener::new(&window, name, move |_| {
                if let Some(app) = weak.upgrade() {
                    guarded(&app, |a| {
                        if (a.session.borrow().network == Network::Offline) == !online { return Ok(()); }
                        Session::network_changed(&a.session, &a.window, online);
                        a.invalidate_reachability()?;
                        a.refresh()
                    });
                }
            })?);
        }
        app.listeners.extend([hash, click, change, submit, storage, visible, hide, show]);
        if let Some(media)=window.match_media("(prefers-color-scheme: dark)")?{
            app.listeners.push(Listener::new(&media,"change",|_|{
                APP.with(|slot|if let Some(a)=slot.borrow().as_ref(){let _=a.borrow().appearance();});
            })?);
        }
        app.timer = Some((timer, tick));
        let backend = app.prefs.active_backend().cloned();
        app.remember_passwords(&app.prefs);
        app.storage_warning(false)?;
        app.reload_logs();
        app.install(&host)?;
        app.install_settings(&host)?;
        app.install_overview(&host)?;
        app.install_gestures()?;
        if !host.has_attribute("data-login"){app.change_connection(backend);}
        app.apply_preferences();
        app.navigate(true)?;
        let count=resumed.unwrap_or_else(crate::migration::skipped);
        if count>0{crate::transfer::notice(&window,count)}
    }
    if let Some(s)=&app.borrow().storage{
        let _=crate::transfer::apply(&window,s);
        if resumed.is_none(){let _=crate::transfer::action(&window,s,"auto-url");}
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
    crate::offline::start();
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

pub(crate) use settings_page::label_editor::open as open_labels;
pub(crate) use backend::name as backend_name;
