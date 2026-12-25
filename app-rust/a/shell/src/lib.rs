#[path = "../../../traffic.rs"]
mod traffic;
mod charts;
mod overlays;
mod panel;
mod reorder;
mod table;

#[cfg(not(feature = "inline-globe"))]
use js_sys::Promise;
use leptos::prelude::*;
use scene::Scene;
use std::{cell::RefCell, hint::black_box, rc::{Rc, Weak}};
use wasm_bindgen::{JsCast, JsValue, prelude::*};
#[cfg(not(feature = "inline-globe"))]
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Document, Element, Event, EventTarget, Window};

#[cfg(not(feature = "inline-globe"))]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = nodekeepLoadGlobe)]
    fn load_globe() -> Promise;

    type GlobeModule;

    #[wasm_bindgen(method, catch, structural)]
    fn mount(this: &GlobeModule, host: Element, scene: &[u8], dark: bool) -> Result<Globe, JsValue>;

    #[wasm_bindgen(method, catch, structural)]
    fn measure_receive(this: &GlobeModule, scene: &[u8], parse: bool) -> Result<f64, JsValue>;

    type Globe;

    #[wasm_bindgen(method, structural)]
    fn free(this: &Globe);

    #[wasm_bindgen(method, structural)]
    fn theme(this: &Globe, dark: bool);
}

#[cfg(feature = "inline-globe")]
use globe::Globe;

type Receive = Box<dyn Fn(&[u8], bool) -> Result<f64, JsValue>>;

#[cfg(not(feature = "inline-globe"))]
async fn globe_module() -> Result<GlobeModule, JsValue> {
    Ok(JsFuture::from(load_globe()).await?.unchecked_into::<GlobeModule>())
}

#[cfg(feature = "inline-globe")]
async fn globe_module() -> Result<(), JsValue> { Ok(()) }

#[cfg(not(feature = "inline-globe"))]
fn activate(module: GlobeModule, host: Element, scene: &[u8], dark: bool) -> Result<(Globe, Receive), JsValue> {
    let globe = module.mount(host, scene, dark)?;
    Ok((globe, Box::new(move |bytes, parse| module.measure_receive(bytes, parse))))
}

#[cfg(feature = "inline-globe")]
fn activate(_: (), host: Element, scene: &[u8], dark: bool) -> Result<(Globe, Receive), JsValue> {
    Ok((globe::mount(host, scene, dark)?, Box::new(globe::measure_receive)))
}

struct Listener {
    target: EventTarget,
    event: &'static str,
    callback: Closure<dyn FnMut(Event)>,
}

impl Listener {
    fn new(target: &EventTarget, event: &'static str, handler: impl FnMut(Event) + 'static) -> Result<Self, JsValue> {
        let callback = Closure::new(handler);
        target.add_event_listener_with_callback(event, callback.as_ref().unchecked_ref())?;
        Ok(Self { target: target.clone(), event, callback })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.target.remove_event_listener_with_callback(self.event, self.callback.as_ref().unchecked_ref());
    }
}

#[component]
fn App() -> impl IntoView {
    view! {
        <header>
            <h1>"NodeKeep Rust prototypes"</h1>
            <button id="theme" type="button" aria-pressed="false">"Dark theme"</button>
        </header>
        <nav aria-label="Prototypes">
            <a href="#/">"Home"</a>
            <a href="#/globe">"Globe"</a>
            <a href="#/charts">"Charts & topology"</a>
            <a href="#/sort">"Reordering"</a>
            <a href="#/table">"Large table"</a>
            <a href="#/overlays">"Overlays"</a>
        </nav>
        <main id="sample"></main>
    }
}

struct Shell {
    window: Window,
    document: Document,
    main: Element,
    theme_button: Element,
    dark: bool,
    route: String,
    generation: u64,
    globe: Option<Globe>,
    transfer: Option<Listener>,
    panel: Option<panel::Panel>,
    _listeners: Vec<Listener>,
}

thread_local! {
    static SHELL: RefCell<Option<Rc<RefCell<Shell>>>> = const { RefCell::new(None) };
}

impl Shell {
    fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        self.apply_theme();
    }

    fn apply_theme(&self) {
        let pressed = if self.dark { "true" } else { "false" };
        let theme = if self.dark { "dark" } else { "light" };
        let _ = self.theme_button.set_attribute("aria-pressed", pressed);
        if let Some(root) = self.document.document_element() {
            let _ = root.set_attribute("data-theme", theme);
        }
        if let Some(globe) = &self.globe {
            globe.theme(self.dark);
        }
        if let Some(redraw) = self.panel.as_ref().and_then(|panel| panel.theme.as_ref()) {
            redraw();
        }
    }

    fn navigate(shell: &Rc<RefCell<Self>>) -> Result<(), JsValue> {
        let mut state = shell.borrow_mut();
        let route = state.window.location().hash()?;
        if route == state.route && state.generation > 0 {
            return Ok(());
        }
        state.release_globe();
        state.generation += 1;
        state.route = route.clone();
        state.transfer.take();
        state.panel.take();
        state.main.set_text_content(None);
        state.main.remove_attribute("data-globe")?;
        state.main.remove_attribute("aria-live")?;
        let links = state.document.query_selector_all("nav a")?;
        for index in 0..links.length() {
            if let Some(link) = links.item(index).and_then(|link| link.dyn_into::<Element>().ok()) {
                if link.get_attribute("href").as_deref() == Some(if route.is_empty() { "#/" } else { &route }) {
                    link.set_attribute("aria-current", "page")?;
                } else {
                    link.remove_attribute("aria-current")?;
                }
            }
        }
        match route.as_str() {
            "" | "#/" => state.main.set_text_content(Some("Choose a prototype to open it.")),
            "#/globe" => {
                state.main.set_inner_html("<p role='status'>Loading the globe module…</p>");
                let generation = state.generation;
                let weak = Rc::downgrade(shell);
                spawn_local(async move { open_globe(weak, generation).await; });
            }
            "#/charts" => state.panel = Some(charts::mount(&state.window, &state.document, &state.main)?),
            "#/sort" => state.panel = Some(reorder::mount(&state.window, &state.document, &state.main)?),
            "#/table" => state.panel = Some(table::mount(&state.window, &state.document, &state.main)?),
            "#/overlays" => state.panel = Some(overlays::mount(&state.window, &state.document, &state.main)?),
            _ => state.main.set_text_content(Some("Prototype page not found.")),
        }
        Ok(())
    }

    fn release_globe(&mut self) {
        #[cfg(not(feature = "inline-globe"))]
        if let Some(globe) = self.globe.take() { globe.free(); }
        #[cfg(feature = "inline-globe")]
        self.globe.take();
    }
}

async fn open_globe(shell: Weak<RefCell<Shell>>, generation: u64) {
    let loaded = globe_module().await;
    let Some(shell) = shell.upgrade() else { return; };
    let mut state = shell.borrow_mut();
    if state.generation != generation {
        return;
    }
    let result = loaded.and_then(|module| {
        let scene = Scene::sample().encode().map_err(|e| e.to_string())?;
        let (globe, receive) = activate(module, state.main.clone(), &scene, state.dark)?;
        state.globe = Some(globe);
        let testing = state.window.location().search().is_ok_and(|query| query == "?measure-transfer");
        if testing {
            state.transfer = Some(add_transfer_measure(&state, receive)?);
        }
        Ok(())
    });
    if let Err(error) = result {
        state.release_globe();
        let detail = error.as_string().unwrap_or_else(|| "Reload this page to retry.".into());
        state.main.set_text_content(Some(&format!("Globe unavailable. {detail}")));
        let _ = state.main.set_attribute("aria-live", "polite");
    }
}

fn add_transfer_measure(state: &Shell, receive: Receive) -> Result<Listener, JsValue> {
    let button = state.document.create_element("button")?;
    button.set_attribute("id", "measure-transfer")?;
    button.set_text_content(Some("Measure scene transfer"));
    state.main.append_child(&button)?;
    let output = state.document.create_element("output")?;
    output.set_attribute("id", "transfer-result")?;
    state.main.append_child(&output)?;
    let performance = state.window.performance().ok_or("Performance API unavailable")?;
    Listener::new(&button, "click", move |_| {
        let scene = Scene::sample();
        let mut large = Scene::sample();
        for _ in 0..127 {
            let fixture = Scene::sample();
            let base = large.markers.len();
            large.markers.extend(fixture.markers);
            large.routes.extend(fixture.routes.into_iter().map(|mut route| {
                route.from += base;
                route.to += base;
                route
            }));
        }
        let measure = |scene: Scene, runs: u32, bridge_runs: u32| -> Result<String, JsValue> {
            let start = performance.now();
            let mut bytes = Vec::new();
            for _ in 0..runs {
                bytes = black_box(scene.encode().map_err(|e| e.to_string())?);
            }
            let serialize = performance.now() - start;
            let start = performance.now();
            for _ in 0..bridge_runs { receive(black_box(&[]), false)?; }
            let empty = performance.now() - start;
            let start = performance.now();
            for _ in 0..bridge_runs { receive(&bytes, false)?; }
            let copy = performance.now() - start;
            let start = performance.now();
            let mut parse = 0.0;
            for _ in 0..runs { parse += receive(&bytes, true)?; }
            let end_to_end = performance.now() - start;
            Ok(format!("{{\"bytes\":{},\"markers\":{},\"routes\":{},\"runs\":{runs},\"bridgeRuns\":{bridge_runs},\"serializeMs\":{serialize},\"emptyBridgeMs\":{empty},\"copyBridgeMs\":{copy},\"parseInsideMs\":{parse},\"copyWithParseMs\":{end_to_end}}}", bytes.len(), scene.markers.len(), scene.routes.len()))
        };
        let result = measure(scene, 2_000, 10_000)
            .and_then(|small| measure(large, 128, 5_000).map(|large| format!("[{small},{large}]")));
        match result {
            Ok(data) => output.set_text_content(Some(&data)),
            Err(error) => output.set_text_content(error.as_string().as_deref()),
        }
    })
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("Missing browser window")?;
    let document = window.document().ok_or("Missing browser document")?;
    let app = document.get_element_by_id("app").ok_or("Missing application mount point")?;
    app.set_text_content(None);
    leptos::mount::mount_to(app.dyn_into()?, App).forget();
    let main = document.get_element_by_id("sample").ok_or("Missing sample mount point")?;
    let theme_button = document.get_element_by_id("theme").ok_or("Missing theme button")?;
    let dark = window.match_media("(prefers-color-scheme: dark)")?.is_some_and(|q| q.matches());
    let state = Rc::new(RefCell::new(Shell {
        window: window.clone(), document, main, theme_button: theme_button.clone(), dark,
        route: String::new(), generation: 0, globe: None, transfer: None, panel: None, _listeners: Vec::new(),
    }));
    let weak = Rc::downgrade(&state);
    let theme = Listener::new(&theme_button, "click", move |_| {
        if let Some(state) = weak.upgrade() { state.borrow_mut().toggle_theme(); }
    })?;
    let weak = Rc::downgrade(&state);
    let hash = Listener::new(&window, "hashchange", move |_| {
        if let Some(state) = weak.upgrade() && let Err(error) = Shell::navigate(&state) {
            state.borrow().main.set_text_content(error.as_string().as_deref());
        }
    })?;
    state.borrow_mut()._listeners.extend([theme, hash]);
    state.borrow().apply_theme();
    Shell::navigate(&state)?;
    SHELL.with(|shell| shell.replace(Some(state)));
    Ok(())
}
