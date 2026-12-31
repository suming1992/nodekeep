// Optional browser integration. Keep exceptions and rejected promises out of the app's
// fatal error path, including on insecure origins and in restricted web views.
use crate::idb::{J, R, call, deferred, get, global, object, run, send};
use js_sys::{Array, Function, Promise};
use std::cell::RefCell;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Element, Url};

fn text(o: &J, key: &str) -> R<String> {
    get(o, key)?.as_string().ok_or(J::NULL)
}

pub fn installed() -> bool {
    let Some(window) = web_sys::window() else { return false };
    window.match_media("(display-mode: standalone)").ok().flatten().is_some_and(|m| m.matches())
        || get(&window.navigator(), "standalone").is_ok_and(|v| v.is_truthy())
}

fn container() -> R {
    let window = global();
    if !get(&window, "isSecureContext")?.is_truthy() { return Err(J::NULL); }
    let sw = get(&get(&window, "navigator")?, "serviceWorker")?;
    if !get(&sw, "getRegistration")?.is_function() || !get(&sw, "register")?.is_function() {
        return Err(J::NULL);
    }
    Ok(sw)
}

fn url(path: &str, base: &str) -> R<String> {
    Ok(Url::new_with_base(path, base)?.href())
}

fn scope() -> R<String> {
    url("./", &text(&get(&global(), "location")?, "href")?)
}

fn first(reg: &J, order: [&str; 3]) -> R {
    for key in order {
        let worker = get(reg, key)?;
        if worker.is_truthy() { return Ok(worker); }
    }
    Ok(J::NULL)
}

async fn register(sw: &J, root: &Element) -> R<()> {
    let scope = scope()?;
    let old = run(sw, "getRegistration", &[scope.as_str().into()]).await?;
    let mut path = "./nodekeep-beta-sw.js";
    if old.is_truthy() && text(&old, "scope")? == scope {
        let worker = first(&old, ["active", "waiting", "installing"])?;
        if worker.is_truthy() && text(&worker, "scriptURL")? == url("sw.js", &scope)? {
            path = "./sw.js";
        }
    }
    let options = object(&[("scope", "./".into()), ("updateViaCache", "none".into())])?;
    let reg = run(sw, "register", &[path.into(), options]).await?;
    if let Ok(controller) = get(sw, "controller") && controller.is_truthy() {
        let release = root.get_attribute("data-release").unwrap_or_default();
        let message = object(&[("type", "NODEKEEP_STARTED".into()), ("release", release.into())])?;
        let _ = call(&controller, "postMessage", &[message]);
    }
    if get(&reg, "active")?.is_truthy() {
        spawn_local(async move { let _ = run(&reg, "update", &[]).await; });
    }
    Ok(())
}

pub fn start() {
    spawn_local(async {
        let Some(root) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) else { return };
        let state = match container() {
            Err(_) => "unavailable",
            Ok(sw) => if register(&sw, &root).await.is_ok() { "registered" } else { "registration-failed" },
        };
        let _ = root.set_attribute("data-offline", state);
    });
}

// A single deadline covers lookup, update and activation. A late lookup must
// never start an update after the timer fired or the document was restored.
async fn until(work: J, deadline: &Promise) -> R {
    let value = JsFuture::from(Promise::race(&Array::of2(&work, deadline))).await?;
    if value.as_bool() == Some(false) { Err(J::NULL) } else { Ok(value) }
}

async fn check(deadline: &Promise) -> R<()> {
    let sw = container()?;
    let scope = scope()?;
    let reg = until(call(&sw, "getRegistration", &[scope.as_str().into()])?, deadline).await?;
    if !reg.is_truthy() || text(&reg, "scope")? != scope || !get(&reg, "active")?.is_truthy() {
        return Ok(());
    }
    let allowed = [url("sw.js", &scope)?, url("nodekeep-beta-sw.js", &scope)?];
    for key in ["active", "installing", "waiting"] {
        let worker = get(&reg, key)?;
        if worker.is_truthy() && !allowed.contains(&text(&worker, "scriptURL")?) { return Ok(()); }
    }
    until(call(&reg, "update", &[])?, deadline).await?;
    let next = first(&reg, ["installing", "waiting", "active"])?;
    if !next.is_truthy() { return Ok(()); }
    loop {
        let (changed, ready, _) = deferred();
        let args = ["statechange".into(), ready.into()];
        call(&next, "addEventListener", &args)?;
        let state = text(&next, "state");
        let waiting = matches!(&state, Ok(s) if s != "activated" && s != "redundant");
        let result = if waiting { until(changed.into(), deadline).await } else { Ok(J::NULL) };
        let _ = call(&next, "removeEventListener", &args);
        result?;
        if !waiting { return Ok(()); }
    }
}

thread_local! {
    static REFRESH: RefCell<Option<(Function, Element)>> = const { RefCell::new(None) };
}

pub fn restored() {
    if let Some((cancel, button)) = REFRESH.take() {
        send(&cancel, false.into());
        let _ = button.remove_attribute("disabled");
        button.set_inner_html(crate::icons::ARROW_PATH);
    }
}

pub fn refresh(button: Element) {
    let Some(window) = web_sys::window() else { return };
    if REFRESH.with_borrow(Option::is_some) { return; }
    let (deadline, finish, _) = deferred();
    let _ = button.set_attribute("disabled", "");
    button.set_inner_html("<i class=\"ui-spin\"></i>");
    REFRESH.set(Some((finish.clone(), button)));
    spawn_local(async move {
        if window.navigator().on_line()
            && let Ok(timer) = window.set_timeout_with_callback_and_timeout_and_arguments_1(&finish, 5000, &J::FALSE)
        {
            let _ = check(&deadline).await;
            window.clear_timeout_with_handle(timer);
        }
        if REFRESH.with_borrow(|v| v.as_ref().is_some_and(|(id, _)| id == &finish)) {
            let _ = window.location().reload();
        }
    });
}
