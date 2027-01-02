//! One reader handles interleaved target events, including while the test is idle.
use super::{launch::Process, websocket as ws, *};
use std::{
    collections::{BTreeMap, VecDeque},
    net::{TcpStream, Shutdown},
    sync::{Arc, Mutex, mpsc},
    io::BufReader,
};
#[derive(Clone)]
pub struct Page {
    session: String,
    target: String,
}
#[derive(Clone, Debug)]
pub enum Action {
    Allow,
    Block,
    Fulfill(Response),
}
type Rule = Arc<dyn Fn(&Value) -> Action + Send + Sync>;
#[derive(Default)]
struct Feed {
    events: VecDeque<Value>,
    rules: BTreeMap<String, Rule>,
    closed: std::collections::BTreeSet<String>,
    dropped: usize,
}
type Shared = Arc<Mutex<Feed>>;
type Writer = Arc<Mutex<TcpStream>>;
pub struct Browser {
    process: Option<Process>,
    pub version: String,
    feed: Shared,
    writer: Writer,
    reader: Option<thread::JoinHandle<()>>,
    replies: mpsc::Receiver<Value>,
    id: i64,
    pub timeout: Duration,
    verified: bool,
}
fn local(url: &str) -> bool {
    url.strip_prefix("http://127.0.0.1:")
        .and_then(|s| s.split(['/', '?', '#']).next())
        .is_some_and(|s| {
            s.len() == 5 && s.bytes().all(|c| c.is_ascii_digit())
                && s.parse::<u16>().is_ok_and(|p| (48100..=48199).contains(&p))
        })
}
fn write(writer: &Writer, v: &Value) -> Result<()> {
    ws::send(&mut *writer.lock().unwrap(), true, 1, &serde_json::to_vec(v)?)
}
fn intercept(v: &Value, rule: Option<Rule>, id: i64) -> Value {
    let q = &v["params"];
    let request = &q["request"];
    let action = if local(request["url"].as_str().unwrap_or("")) {
        rule.map_or(Action::Allow, |r| r(request))
    } else {
        Action::Block
    };
    let (method, mut params) = match action {
        Action::Allow => ("Fetch.continueRequest", json!({})),
        Action::Block => {
            ("Fetch.failRequest", json!({ "errorReason" : "BlockedByClient" }))
        }
        Action::Fulfill(r) => {
            let mut h = vec![json!({ "name" : "Content-Type", "value" : r.mime })];
            for (k, v) in r.headers {
                h.push(json!({ "name" : k, "value" : v }))
            }
            (
                "Fetch.fulfillRequest",
                json!(
                    { "responseCode" : r.status, "responseHeaders" : h, "body" :
                    ws::base64(& r.body) }
                ),
            )
        }
    };
    params["requestId"] = q["requestId"].clone();
    json!(
        { "sessionId" : v["sessionId"], "id" : id, "method" : method, "params" : params }
    )
}
fn read_loop(
    mut r: BufReader<TcpStream>,
    writer: Writer,
    feed: Shared,
    tx: mpsc::Sender<Value>,
) -> Result<()> {
    let mut auto_id = 0i64;
    loop {
        let (op, b) = ws::receive(
            &mut r,
            true,
            |op, b| ws::send(&mut *writer.lock().unwrap(), true, op, b),
        )?;
        if op == 8 {
            return Ok(());
        }
        let v: Value = serde_json::from_slice(&b)?;
        if let Some(id) = v["id"].as_i64() {
            if id > 0 {
                tx.send(v).map_err(|_| bad("receiver gone"))?;
                continue;
            }
            if v.get("error").is_none() {
                continue;
            }
        }
        if v["method"] == "Fetch.requestPaused" {
            let rule = feed
                .lock()
                .unwrap()
                .rules
                .get(v["sessionId"].as_str().unwrap_or(""))
                .cloned();
            auto_id -= 1;
            write(&writer, &intercept(&v, rule, auto_id))?;
        }
        feed.lock().unwrap().record(v);
    }
}
impl Feed {
    fn record(&mut self, event: Value) {
        if event["sessionId"].as_str().is_some_and(|id| self.closed.contains(id)) {
            return;
        }
        if self.events.len() == 4096 {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(event);
    }

    fn forget(&mut self, session: String) {
        self.rules.remove(&session);
        self.events.retain(|v| v["sessionId"] != session);
        self.closed.insert(session);
    }
}

fn wait_error(selector: &str, start: Instant, error: Error) -> Error {
    if error.kind() != ErrorKind::TimedOut { return error; }
    Error::new(error.kind(), format!("waiting for {selector:?} after {:?}: {error}", start.elapsed()))
}

fn key_event(kind: &str, key: &str, vk: u32, modifiers: u8) -> Result<Value> {
    if modifiers > 15 { return Err(bad("invalid CDP modifiers")); }
    let mut args = json!({"type":kind,"key":key,"windowsVirtualKeyCode":vk,"modifiers":modifiers});
    if kind == "rawKeyDown" && key.eq_ignore_ascii_case("a") && matches!(modifiers, 2 | 4) {
        args["commands"] = json!(["selectAll"]);
    }
    Ok(args)
}

impl Browser {
    pub fn launch() -> Result<Self> {
        Self::connect(Process::start(false)?)
    }
    #[cfg(test)]
    pub(crate) fn launch_webgl() -> Result<Self> {
        Self::connect(Process::start(true)?)
    }
    /// Relaunch using only this instance's private profile. Old page handles expire.
    pub fn restart(mut self) -> Result<Self> {
        self.disconnect();
        Self::connect(self.process.take().unwrap().restart()?)
    }
    fn connect(mut process: Process) -> Result<Self> {
        let pid = process.pid();
        let (version, path) = process.version(Duration::from_secs(30))?;
        let r = ws::connect(process.port, &path, false)?;
        r.get_ref().set_read_timeout(None)?;
        let writer = Arc::new(Mutex::new(r.get_ref().try_clone()?));
        let feed = Shared::default();
        let (tx, replies) = mpsc::channel();
        let (w, f) = (writer.clone(), feed.clone());
        let reader = Some(
            thread::spawn(move || {
                let _ = read_loop(r, w, f, tx);
            }),
        );
        let mut this = Self {
            process: Some(process),
            version,
            writer,
            reader,
            replies,
            feed,
            id: 0,
            timeout: Duration::from_secs(10),
            verified: false,
        };
        let info = this.send(None, "SystemInfo.getProcessInfo", json!({}))?;
        if !info["processInfo"]
            .as_array()
            .is_some_and(|v| {
                v.iter().any(|p| p["type"] == "browser" && p["id"] == pid)
            })
        {
            return Err(bad("debugger does not belong to child"));
        }
        this.verified = true;
        Ok(this)
    }
    fn send(
        &mut self,
        page: Option<&Page>,
        method: &str,
        params: Value,
    ) -> Result<Value> {
        self.id += 1;
        let mut q = json!({ "id" : self.id, "method" : method, "params" : params });
        if let Some(p) = page {
            q["sessionId"] = json!(p.session);
        }
        write(&self.writer, &q)?;
        let start = Instant::now();
        loop {
            let v = self
                .replies
                .recv_timeout(self.timeout.saturating_sub(start.elapsed()))
                .map_err(|e| Error::new(
                    if e == mpsc::RecvTimeoutError::Timeout {
                        ErrorKind::TimedOut
                    } else {
                        ErrorKind::BrokenPipe
                    },
                    format!("{method}: {e}"),
                ))?;
            if v["id"] != self.id {
                continue;
            }
            if v.get("sessionId") != q.get("sessionId") {
                return Err(bad("response session"));
            }
            if let Some(err) = v.get("error") {
                return Err(Error::other(format!("{method}: {err}")));
            }
            return Ok(v["result"].clone());
        }
    }
    pub fn page(&mut self) -> Result<Page> {
        check_window()?;
        let id = self
            .send(
                None,
                "Target.createTarget",
                json!({ "url" : "about:blank" }),
            )?["targetId"]
            .clone();
        let session = self
            .send(
                None,
                "Target.attachToTarget",
                json!({ "targetId" : id, "flatten" : true }),
            )?["sessionId"]
            .clone();
        let page = Page {
            session: session.as_str().ok_or_else(|| bad("session"))?.into(),
            target: id.as_str().ok_or_else(|| bad("target"))?.into(),
        };
        for name in [
            "Page.enable",
            "Network.enable",
            "DOM.enable",
            "DOMStorage.enable",
            "ServiceWorker.enable",
            "Fetch.enable",
        ] {
            self.send(Some(&page), name, json!({}))?;
        }
        self.viewport(&page, 1440, 900, false, 1)?;
        Ok(page)
    }
    pub fn viewport(
        &mut self,
        p: &Page,
        width: u32,
        height: u32,
        mobile: bool,
        cpu: u32,
    ) -> Result<()> {
        self.send(
            Some(p),
            "Emulation.setDeviceMetricsOverride",
            json!(
                { "width" : width, "height" : height, "deviceScaleFactor" : 1, "mobile" :
                mobile }
            ),
        )?;
        self.send(
            Some(p),
            "Emulation.setTouchEmulationEnabled",
            json!({ "enabled" : mobile }),
        )?;
        self.send(Some(p), "Emulation.setCPUThrottlingRate", json!({ "rate" : cpu }))?;
        Ok(())
    }
    pub fn bypass_worker(&mut self, p: &Page, bypass: bool) -> Result<()> {
        self.send(
            Some(p),
            "Network.setBypassServiceWorker",
            json!({ "bypass" : bypass }),
        )?;
        Ok(())
    }
    pub fn intercept(
        &self,
        p: &Page,
        rule: impl Fn(&Value) -> Action + Send + Sync + 'static,
    ) {
        self.feed.lock().unwrap().rules.insert(p.session.clone(), Arc::new(rule));
    }
    pub fn events(&self, p: &Page) -> Vec<Value> {
        self.feed
            .lock()
            .unwrap()
            .events
            .iter()
            .filter(|v| v["sessionId"] == p.session)
            .cloned()
            .collect()
    }
    pub fn dropped_events(&self) -> usize {
        self.feed.lock().unwrap().dropped
    }
    pub fn goto(&mut self, p: &Page, url: &str) -> Result<()> {
        check_window()?;
        if !local(url) {
            return Err(bad("loopback origin required"));
        }
        let v = self.send(Some(p), "Page.navigate", json!({ "url" : url }))?;
        if let Some(e) = v["errorText"].as_str() {
            return Err(Error::other(e.to_owned()));
        }
        Ok(())
    }
    pub fn reload(&mut self, p: &Page) -> Result<()> {
        self.send(Some(p), "Page.reload", json!({}))?;
        Ok(())
    }
    pub fn offline(&mut self, p: &Page, offline: bool) -> Result<()> {
        self.send(
            Some(p),
            "Network.emulateNetworkConditions",
            json!(
                { "offline" : offline, "latency" : 0, "downloadThroughput":- 1,
                "uploadThroughput":- 1 }
            ),
        )?;
        Ok(())
    }
    pub fn node(&mut self, p: &Page, selector: &str) -> Result<i64> {
        let root = self.send(Some(p), "DOM.getDocument", json!({ "depth" : 0 }))?;
        let n = self
            .send(
                Some(p),
                "DOM.querySelector",
                json!({ "nodeId" : root["root"] ["nodeId"], "selector" : selector }),
            )?;
        n["nodeId"].as_i64().ok_or_else(|| bad("node"))
    }
    pub fn wait(&mut self, p: &Page, selector: &str) -> Result<Duration> {
        let start = Instant::now();
        wait_for(
            self.timeout,
            Duration::from_millis(50),
            || match self.node(p, selector) {
                Err(e) if e.to_string().contains("Could not find node") => Ok(false),
                r => r.map(|id| id != 0),
            },
        ).map_err(|e| wait_error(selector, start, e))
    }
    pub fn attr(
        &mut self,
        p: &Page,
        selector: &str,
        key: &str,
    ) -> Result<Option<String>> {
        let id = self.node(p, selector)?;
        let v = self.send(Some(p), "DOM.getAttributes", json!({ "nodeId" : id }))?;
        Ok(
            v["attributes"]
                .as_array()
                .ok_or_else(|| bad("attributes"))?
                .chunks_exact(2)
                .find(|a| a[0] == key)
                .and_then(|a| a[1].as_str())
                .map(String::from),
        )
    }
    /// Read descendant text nodes, without evaluating code or entering shadow trees.
    pub fn text(&mut self, p: &Page, selector: &str) -> Result<Option<String>> {
        let id = self.node(p, selector)?;
        if id == 0 {
            return Ok(None);
        }
        let result = self.send(
            Some(p),
            "DOM.describeNode",
            json!({"nodeId": id, "depth": -1, "pierce": false}),
        )?;
        descendant_text(&result["node"]).map(Some)
    }

    pub fn title(&mut self, p: &Page) -> Result<String> {
        let raw = self.text(p, "head > title")?.unwrap_or_default();
        Ok(html_title(&raw))
    }

    pub fn click_selector(&mut self, p: &Page, selector: &str) -> Result<()> {
        let id = self.node(p, selector)?;
        self.send(Some(p), "DOM.scrollIntoViewIfNeeded", json!({ "nodeId" : id }))?;
        let v = self.send(Some(p), "DOM.getBoxModel", json!({ "nodeId" : id }))?;
        let q = &v["model"]["border"];
        let at = |i: usize| q[i].as_f64().ok_or_else(|| bad("box"));
        self.click(p, (at(0)? + at(4)?) / 2., (at(1)? + at(5)?) / 2.)
    }
    pub fn mouse(&mut self, p: &Page, params: Value) -> Result<()> {
        self.send(Some(p), "Input.dispatchMouseEvent", params)?;
        Ok(())
    }
    pub fn click(&mut self, p: &Page, x: f64, y: f64) -> Result<()> {
        for kind in ["mousePressed", "mouseReleased"] {
            self.mouse(
                p,
                json!(
                    { "type" : kind, "x" : x, "y" : y, "button" : "left", "clickCount" :
                    1 }
                ),
            )?
        }
        Ok(())
    }
    pub fn touch(&mut self, p: &Page, kind: &str, points: &[(f64, f64)]) -> Result<()> {
        let points: Vec<_> = points
            .iter()
            .enumerate()
            .map(|(id, (x, y))| json!({ "id" : id, "x" : x, "y" : y }))
            .collect();
        self.send(
            Some(p),
            "Input.dispatchTouchEvent",
            json!({ "type" : kind, "touchPoints" : points }),
        )?;
        Ok(())
    }
    pub fn input(&mut self, p: &Page, text: &str) -> Result<()> {
        self.send(Some(p), "Input.insertText", json!({ "text" : text }))?;
        Ok(())
    }
    pub fn key(&mut self, p: &Page, key: &str, vk: u32) -> Result<()> {
        self.chord(p, key, vk, 0)
    }
    /// CDP modifier bits: Alt 1, Control 2, Meta 4, Shift 8.
    pub fn chord(&mut self, p: &Page, key: &str, vk: u32, modifiers: u8) -> Result<()> {
        let down = key_event("rawKeyDown", key, vk, modifiers)?;
        let up = key_event("keyUp", key, vk, modifiers)?;
        let pressed = self.send(Some(p), "Input.dispatchKeyEvent", down);
        let released = self.send(Some(p), "Input.dispatchKeyEvent", up);
        pressed?;
        released?;
        Ok(())
    }
    pub fn clear(&mut self, p: &Page, selector: &str) -> Result<()> {
        self.wait(p, selector)?;
        let id = self.node(p, selector)?;
        let attrs = self.send(Some(p), "DOM.getAttributes", json!({"nodeId":id}))?;
        if attrs["attributes"].as_array().ok_or_else(|| bad("attributes"))?
            .chunks_exact(2).any(|a| a[0] == "disabled" || a[0] == "readonly") {
            return Err(bad("field is not editable"));
        }
        self.send(Some(p), "DOM.focus", json!({"nodeId":id}))?;
        if self.node(p, &format!(":is({selector}):focus:is(input,textarea)"))? == 0 {
            return Err(bad("expected a focused input or textarea"));
        }
        self.chord(p, "a", 65, 4)?;
        self.key(p, "Backspace", 8)
    }
    pub fn fill(&mut self, p: &Page, selector: &str, value: &str) -> Result<()> {
        self.clear(p, selector)?;
        if !value.is_empty() {
            if self.node(p, &format!(":is({selector}):focus:is(input,textarea)"))? == 0 {
                return Err(bad("field lost focus"));
            }
            self.input(p, value)?;
        }
        Ok(())
    }
    pub fn screenshot(&mut self, p: &Page) -> Result<Vec<u8>> {
        let v = self
            .send(Some(p), "Page.captureScreenshot", json!({ "format" : "png" }))?;
        ws::decode(v["data"].as_str().ok_or_else(|| bad("screenshot"))?)
    }
    pub fn close_page(&mut self, p: Page) -> Result<()> {
        self.send(None, "Target.closeTarget", json!({ "targetId" : p.target }))?;
        self.feed.lock().unwrap().forget(p.session);
        Ok(())
    }
    pub fn close(mut self) -> Result<()> {
        self.disconnect();
        self.process.take().unwrap().shutdown()
    }
    fn disconnect(&mut self) {
        if let Some(t) = self.reader.take() {
            if self.verified {
                self.timeout = Duration::from_millis(700);
                let _ = self.send(None, "Browser.close", json!({}));
            }
            let _ = self.writer.lock().unwrap().shutdown(Shutdown::Both);
            let _ = t.join();
        }
    }
}
impl Drop for Browser {
    fn drop(&mut self) {
        self.disconnect();
    }
}
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cached {
    pub url: String,
    pub status: u16,
    pub sha256: String,
}
impl Browser {
    pub fn storage(
        &mut self,
        p: &Page,
        origin: &str,
    ) -> Result<BTreeMap<String, String>> {
        if !local(origin) {
            return Err(bad("origin"));
        }
        let r = self
            .send(
                Some(p),
                "DOMStorage.getDOMStorageItems",
                json!(
                    { "storageId" : { "securityOrigin" : origin, "isLocalStorage" : true
                    } }
                ),
            )?;
        r["entries"]
            .as_array()
            .ok_or_else(|| bad("storage"))?
            .iter()
            .map(|a| Ok((
                a[0].as_str().ok_or_else(|| bad("key"))?.to_owned(),
                a[1].as_str().ok_or_else(|| bad("value"))?.to_owned(),
            )))
            .collect()
    }
    pub fn store(
        &mut self,
        p: &Page,
        origin: &str,
        key: &str,
        value: &str,
    ) -> Result<()> {
        if !local(origin) {
            return Err(bad("origin"));
        }
        self.send(
            Some(p),
            "DOMStorage.setDOMStorageItem",
            json!(
                { "storageId" : { "securityOrigin" : origin, "isLocalStorage" : true },
                "key" : key, "value" : value }
            ),
        )?;
        Ok(())
    }
    pub fn cache_snapshot(
        &mut self,
        p: &Page,
        origin: &str,
        prefixes: &[&str],
        exact: &[&str],
    ) -> Result<BTreeMap<String, Vec<Cached>>> {
        if !local(origin) {
            return Err(bad("origin"));
        }
        let r = self
            .send(
                Some(p),
                "CacheStorage.requestCacheNames",
                json!({ "securityOrigin" : origin }),
            )?;
        let mut out = BTreeMap::new();
        for cache in r["caches"].as_array().ok_or_else(|| bad("caches"))? {
            let name = cache["cacheName"].as_str().ok_or_else(|| bad("cache name"))?;
            if !prefixes.iter().any(|s| name.starts_with(s)) && !exact.contains(&name) {
                continue;
            }
            let id = &cache["cacheId"];
            let entries = self
                .send(
                    Some(p),
                    "CacheStorage.requestEntries",
                    json!({ "cacheId" : id }),
                )?;
            let mut rows = vec![];
            for e in entries["cacheDataEntries"]
                .as_array()
                .ok_or_else(|| bad("entries"))?
            {
                let url = e["requestURL"].as_str().ok_or_else(|| bad("URL"))?;
                let v = self
                    .send(
                        Some(p),
                        "CacheStorage.requestCachedResponse",
                        json!(
                            { "cacheId" : id, "requestURL" : url, "requestHeaders" :
                            e["requestHeaders"] }
                        ),
                    )?;
                let bytes = ws::decode(
                    v["response"]["body"].as_str().ok_or_else(|| bad("cached response"))?,
                )?;
                rows.push(Cached {
                    url: url.into(),
                    status: e["responseStatus"].as_u64().ok_or_else(|| bad("status"))?
                        as u16,
                    sha256: digest(&bytes),
                });
            }
            rows.sort();
            out.insert(name.into(), rows);
        }
        Ok(out)
    }
    /// Load in the frame's network context and hash the returned bytes, without script injection.
    pub fn resource(&mut self, p: &Page, url: &str) -> Result<(Value, Vec<u8>)> {
        if !local(url) {
            return Err(bad("origin"));
        }
        let tree = self.send(Some(p), "Page.getFrameTree", json!({}))?;
        let v = self
            .send(
                Some(p),
                "Network.loadNetworkResource",
                json!(
                    { "frameId" : tree["frameTree"] ["frame"] ["id"], "url" : url,
                    "options" : { "disableCache" : false, "includeCredentials" : false }
                    }
                ),
            )?;
        let resource = &v["resource"];
        let handle = resource["stream"]
            .as_str()
            .ok_or_else(|| Error::other(format!("no resource stream {resource}")))?;
        let result = (|| {
            let mut bytes = vec![];
            loop {
                let chunk = self
                    .send(
                        Some(p),
                        "IO.read",
                        json!({ "handle" : handle, "size" : 262144 }),
                    )?;
                let data = chunk["data"].as_str().ok_or_else(|| bad("data"))?;
                if chunk["base64Encoded"] == true {
                    bytes.extend(ws::decode(data)?)
                } else {
                    bytes.extend(data.as_bytes())
                }
                if bytes.len() > 64 * 1024 * 1024 {
                    return Err(bad("resource too large"));
                }
                if chunk["eof"] == true {
                    break;
                }
            }
            Ok((resource.clone(), bytes))
        })();
        self.send(Some(p), "IO.close", json!({ "handle" : handle }))?;
        result
    }
    pub fn matches_assets(
        &mut self,
        p: &Page,
        base: &str,
        assets: &BTreeMap<String, String>,
    ) -> Result<bool> {
        if !base.ends_with('/') || assets.is_empty() {
            return Err(bad("empty manifest or missing slash"));
        }
        for (name, hash) in assets {
            let (r, b) = self.resource(p, &format!("{base}{name}"))?;
            if r["httpStatusCode"] != 200 || digest(&b) != *hash {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
#[test]
#[ignore = "isolated Chrome only"]
fn exercise() -> Result<()> {
    let server = Server::serve(
        None,
        |_| Response::new(
            200,
            "text/html",
            "<!doctype html><input id=i><input id=c type=checkbox><img src=/blocked>",
        ),
    )?;
    let mut browser = Browser::launch()?;
    println!("{}", browser.version);
    let p = browser.page()?;
    browser
        .intercept(
            &p,
            |r| {
                if r["url"].as_str().unwrap().ends_with("/blocked") {
                    Action::Block
                } else {
                    Action::Allow
                }
            },
        );
    let url = server.url();
    browser.goto(&p, &url)?;
    browser.wait(&p, "#i")?;
    browser.click_selector(&p, "#i")?;
    browser.input(&p, "synthetic")?;
    browser.click_selector(&p, "#c")?;
    browser.wait(&p, "#c:checked")?;
    browser.store(&p, &url, "test", "fixture")?;
    assert_eq!(browser.storage(& p,& url) ? ["test"], "fixture");
    assert!(browser.cache_snapshot(& p,& url,& [""],& []) ?.is_empty());
    assert!(browser.screenshot(& p) ?.starts_with(b"\x89PNG"));
    browser.viewport(&p, 390, 844, true, 1)?;
    browser.touch(&p, "touchStart", &[(100., 200.)])?;
    browser.touch(&p, "touchEnd", &[])?;
    let q = browser.page()?;
    browser
        .intercept(
            &q,
            |_| Action::Fulfill(Response::new(200, "text/html", "<p id=mock>mock</p>")),
        );
    browser.goto(&q, &url)?;
    browser.wait(&q, "#mock")?;
    browser.close_page(q)?;
    browser.offline(&p, true)?;
    browser.offline(&p, false)?;
    assert!(
        browser.events(& p).iter().any(| e | e["method"] == "Network.loadingFailed")
    );
    browser.close_page(p)?;
    let mut browser = browser.restart()?;
    let reopened = browser.page()?;
    browser.goto(&reopened, &url)?;
    browser.wait(&reopened, "#i")?;
    assert_eq!(browser.storage(& reopened, & url) ? ["test"], "fixture");
    assert!(browser.goto(& reopened, "http://192.0.2.1:48100/").is_err());
    assert!(browser.goto(& reopened, "http://127.0.0.1:48099/").is_err());
    browser.close()
}

fn html_title(raw: &str) -> String {
    raw.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

fn descendant_text(node: &Value) -> Result<String> {
    let mut out = String::new();
    let mut pending = vec![node];
    while let Some(current) = pending.pop() {
        match current["nodeType"].as_u64() {
            Some(3 | 4) => {
                out.push_str(current["nodeValue"].as_str().ok_or_else(|| bad("text node"))?);
            }
            Some(1) => {
                let children = match current.get("children") {
                    Some(v) => v.as_array().ok_or_else(|| bad("DOM children"))?.as_slice(),
                    None => &[],
                };
                if let Some(count) = current.get("childNodeCount")
                    && count.as_u64() != Some(children.len() as u64)
                {
                    return Err(bad("incomplete DOM subtree"));
                }
                pending.extend(children.iter().rev());
            }
            Some(7 | 8) => {}
            _ => return Err(bad("unexpected DOM node")),
        }
    }
    Ok(out)
}

#[test]
fn synthetic_dom_responses() -> Result<()> {
    for url in ["https://outside.invalid/", "http://127.0.0.1:48100@outside.invalid/"] {
        let event = json!({"params":{"request":{"url":url}}});
        assert_eq!(intercept(&event, None, -1)["method"], "Fetch.failRequest");
    }
    let result = json!({"node":{"nodeType":1, "childNodeCount":3, "children":[
        {"nodeType":3,"nodeValue":"NodeKeep "},
        {"nodeType":8,"nodeValue":"ignored"},
        {"nodeType":1,"children":[{"nodeType":3,"nodeValue":"加载失败。\n请重新加载。"}]}
    ],"shadowRoots":[{"nodeType":3,"nodeValue":"ignored"}]}});
    assert_eq!(descendant_text(&result["node"])?, "NodeKeep 加载失败。\n请重新加载。");
    assert_eq!(html_title(" \tLocal\n fault\r "), "Local fault");
    assert_eq!(descendant_text(&json!({"nodeType":1,"childNodeCount":0}))?, "");
    assert!(descendant_text(&json!({"nodeType":1,"childNodeCount":1})).is_err());
    assert!(descendant_text(&json!({"nodeType":3})).is_err());
    assert!(descendant_text(&Value::Null).is_err());
    Ok(())
}

#[test]
fn input_and_timeout_data() {
    for mask in [2, 4] {
        assert_eq!(key_event("rawKeyDown", "a", 65, mask).unwrap()["commands"], json!(["selectAll"]));
        assert!(key_event("keyUp", "a", 65, mask).unwrap().get("commands").is_none());
    }
    assert!(key_event("keyUp", "x", 88, 16).is_err());
    let start = Instant::now();
    let e = wait_for(Duration::ZERO, Duration::ZERO, || Ok(false)).unwrap_err();
    let e = wait_error("#port", start, e);
    assert_eq!(e.kind(), ErrorKind::TimedOut);
    assert!(e.to_string().contains("#port") && e.to_string().contains("elapsed"));
    assert_eq!(wait_error("#port", start, bad("DOM")).kind(), ErrorKind::InvalidData);
}

#[test]
fn page_event_cleanup() {
    let mut feed = Feed::default();
    feed.rules.insert("old".into(), Arc::new(|_| Action::Block));
    feed.record(json!({"sessionId":"live"}));
    for _ in 0..4095 { feed.record(json!({"sessionId":"old"})); }
    feed.forget("old".into());
    feed.record(json!({"sessionId":"old"}));
    assert_eq!(feed.events.len(), 1);
    assert_eq!(feed.events[0]["sessionId"], "live");
    assert!(feed.rules.is_empty());
    assert_eq!(feed.dropped, 0);
    for _ in 0..4096 { feed.record(json!({"sessionId":"live"})); }
    feed.forget("live".into());
    assert_eq!(feed.dropped, 1);
}

#[cfg(test)]
impl Browser {
    pub(crate) fn update_worker(&mut self, p: &Page, scope: &str) -> Result<()> {
        if !local(scope) { return Err(bad("worker scope")); }
        self.send(Some(p), "ServiceWorker.updateRegistration", json!({"scopeURL":scope}))?;
        Ok(())
    }
}

// Private, fixture-only CDP operations. No source, method or property supplied
// by callers. Install before navigation, on this one fresh target only.
#[cfg(test)]
impl Browser {
    pub(crate) fn restricted_page(&mut self) -> Result<Page> {
        let p = self.page()?;
        self.send(Some(&p), "Runtime.enable", json!({}))?;
        let mut source = String::new();
        for (owner, field) in [("globalThis", "caches"), ("Navigator.prototype", "locks"),
            ("Navigator.prototype", "serviceWorker"), ("Crypto.prototype", "subtle"),
            ("Crypto.prototype", "randomUUID")] {
            source.push_str(&format!("delete {owner}.{field};"));
        }
        source.push_str("console.info('nk-http', 'caches' in globalThis, 'locks' in navigator, 'serviceWorker' in navigator, 'subtle' in crypto, 'randomUUID' in crypto, typeof crypto.getRandomValues)");
        self.send(Some(&p), "Page.addScriptToEvaluateOnNewDocument", json!({"source":source}))?;
        Ok(p)
    }

    pub(crate) fn verify_restricted(&self, p:&Page, documents:usize) -> Result<()> {
        let mut count=0;
        for e in self.events(p) {
            if e["method"]!="Runtime.consoleAPICalled" {continue}
            let a=&e["params"]["args"];
            if a[0]["value"]!="nk-http"{continue}
            let values:Vec<_>=a.as_array().unwrap().iter().map(|v|v["value"].clone()).collect();
            println!("preload {values:?}");
            if values!=json!(["nk-http",false,false,false,false,false,"function"]).as_array().unwrap().as_slice(){
                return Err(bad("incomplete missing API fixture"));
            }
            count+=1;
        }
        if count!=documents{return Err(bad("missing document confirmation"))}
        Ok(())
    }

    pub(crate) fn stable_display(&mut self,p:&Page)->Result<()> {
        self.send(Some(p),"Emulation.setEmulatedMedia",json!({"features":[
            {"name":"prefers-reduced-motion","value":"reduce"}]}))?;
        self.viewport(p,1440,1100,false,1)
    }

    pub(crate) fn chart_hover(&mut self,p:&Page,kind:&str)->Result<()> {
        let selector=match kind{
            "curve"=>".ov-unit canvas[data-series='0']",
            "node"|"edge"=>"#ov-sankey",
            _=>return Err(bad("unknown plot"))
        };
        let id=self.node(p,selector)?;
        self.send(Some(p),"DOM.scrollIntoViewIfNeeded",json!({"nodeId":id}))?;
        let model=self.send(Some(p),"DOM.getBoxModel",json!({"nodeId":id}))?;
        let q=&model["model"]["content"];
        let at=|i:usize|q[i].as_f64().ok_or_else(||bad("chart bounds"));
        let (left,top,w,h)=(at(0)?,at(1)?,at(2)?-at(0)?,at(5)?-at(1)?);
        let (x,y)=match kind{
            "curve"=>(w-45.,h*0.5),
            "node"=>(w*0.05+7.,h*0.25),
            _=>(w*0.05+23.,h*0.25),
        };
        self.mouse(p,json!({"type":"mouseMoved","x":left+x,"y":top+y}))
    }
}

#[cfg(test)]
pub(crate) mod settings_test_fs {
    use super::*;
    use std::{
        collections::BTreeSet,
        fs::{self, DirBuilder, OpenOptions},
        io::Write,
        os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        path::{Path, PathBuf},
        sync::{Mutex, OnceLock},
    };

    pub(crate) const EXPORT_DIR: &str = "settings-export-local";
    pub(crate) const FIXTURES_DIR: &str = "settings-fixtures-local";
    pub(crate) const EXPORT_FILE: &str = "zashboard-settings.json";

    unsafe extern "C" {
        fn getuid() -> u32;
    }

    fn current_uid() -> u32 {
        unsafe { getuid() }
    }

    fn valid_dir_name(name: &str) -> Result<()> {
        if name.is_empty()
            || name.len() > 80
            || name.starts_with('.')
            || name.bytes().any(|b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        {
            return Err(bad("invalid settings test directory name"));
        }
        Ok(())
    }

    fn valid_file_name(name: &str) -> Result<()> {
        if name.is_empty()
            || name.len() > 120
            || name == "."
            || name == ".."
            || name.starts_with('.')
            || name.bytes().any(|b| !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.'))
        {
            return Err(bad("invalid settings test file name"));
        }
        Ok(())
    }

    fn created_dirs() -> &'static Mutex<BTreeSet<PathBuf>> {
        static CREATED: OnceLock<Mutex<BTreeSet<PathBuf>>> = OnceLock::new();
        CREATED.get_or_init(|| Mutex::new(BTreeSet::new()))
    }

    pub(crate) fn profile_root() -> Result<PathBuf> {
        let prefix = format!("nodekeep-test-{}-", std::process::id());
        let mut found = Vec::new();
        for entry in fs::read_dir("/private/tmp")? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_str().is_some_and(|s| s.starts_with(&prefix)) {
                found.push(entry.path());
            }
        }
        if found.len() != 1 {
            return Err(bad(&format!(
                "expected exactly one test profile for pid, found {}",
                found.len()
            )));
        }
        let root = found.pop().unwrap();
        let meta = fs::symlink_metadata(&root)?;
        if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
            return Err(bad("test profile is not a real directory"));
        }
        if meta.uid() != current_uid() {
            return Err(bad("test profile is not owned by current user"));
        }
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 || mode & 0o700 != 0o700 {
            return Err(bad("test profile permissions are not owner-only 0700-style"));
        }
        let canonical = fs::canonicalize(&root)?;
        if canonical.parent() != Some(Path::new("/private/tmp")) {
            return Err(bad("test profile outside /private/tmp"));
        }
        if !canonical
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.starts_with(&prefix))
        {
            return Err(bad("test profile name does not match pid"));
        }
        Ok(canonical)
    }

    pub(crate) fn create_dir(name: &str) -> Result<PathBuf> {
        valid_dir_name(name)?;
        let root = profile_root()?;
        let path = root.join(name);
        match fs::symlink_metadata(&path) {
            Ok(_) => return Err(bad("settings test subdirectory already exists")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let mut builder = DirBuilder::new();
        builder.mode(0o700);
        builder.create(&path)?;
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink()
            || !meta.file_type().is_dir()
            || meta.uid() != current_uid()
        {
            return Err(bad("new settings test subdirectory metadata mismatch"));
        }
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 || mode & 0o700 != 0o700 {
            return Err(bad("new settings test subdirectory permissions mismatch"));
        }
        let canonical = fs::canonicalize(&path)?;
        if canonical.parent() != Some(root.as_path()) {
            return Err(bad("settings test subdirectory escaped profile"));
        }
        created_dirs()
            .lock()
            .map_err(|_| bad("settings test dir lock poisoned"))?
            .insert(canonical.clone());
        Ok(canonical)
    }

    pub(crate) fn create_settings_dirs() -> Result<(PathBuf, PathBuf)> {
        let export = create_dir(EXPORT_DIR)?;
        let fixtures = match create_dir(FIXTURES_DIR) {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_dir(&export);
                if let Ok(mut set) = created_dirs().lock() {
                    set.remove(&export);
                }
                return Err(e);
            }
        };
        Ok((export, fixtures))
    }

    pub(crate) fn owned_dir(name: &str) -> Result<PathBuf> {
        valid_dir_name(name)?;
        let root = profile_root()?;
        let path = root.join(name);
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink()
            || !meta.file_type().is_dir()
            || meta.uid() != current_uid()
        {
            return Err(bad("settings test subdirectory metadata mismatch"));
        }
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 || mode & 0o700 != 0o700 {
            return Err(bad("settings test subdirectory permissions mismatch"));
        }
        let canonical = fs::canonicalize(&path)?;
        if canonical.parent() != Some(root.as_path()) {
            return Err(bad("settings test subdirectory escaped profile"));
        }
        if !created_dirs()
            .lock()
            .map_err(|_| bad("settings test dir lock poisoned"))?
            .contains(&canonical)
        {
            return Err(bad("settings test subdirectory was not created by this test"));
        }
        Ok(canonical)
    }

    pub(crate) fn owned_file(dir_name: &str, file_name: &str) -> Result<PathBuf> {
        valid_file_name(file_name)?;
        let dir = owned_dir(dir_name)?;
        let path = dir.join(file_name);
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            return Err(bad("settings test file is not a regular file"));
        }
        if meta.uid() != current_uid() || meta.nlink() != 1 {
            return Err(bad("settings test file ownership or link count mismatch"));
        }
        let canonical = fs::canonicalize(&path)?;
        if canonical.parent() != Some(dir.as_path())
            || canonical.file_name().and_then(|n| n.to_str()) != Some(file_name)
        {
            return Err(bad("settings test file escaped directory"));
        }
        Ok(canonical)
    }

    pub(crate) fn write_file(dir_name: &str, file_name: &str, bytes: &[u8]) -> Result<PathBuf> {
        valid_file_name(file_name)?;
        let dir = owned_dir(dir_name)?;
        let path = dir.join(file_name);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        let canonical = owned_file(dir_name, file_name)?;
        if canonical != path {
            return Err(bad("settings test file path changed"));
        }
        Ok(canonical)
    }

    pub(crate) fn read_file(dir_name: &str, file_name: &str) -> Result<Vec<u8>> {
        let path = owned_file(dir_name, file_name)?;
        fs::read(path)
    }

    pub(crate) fn remove_file_if_exists(dir_name: &str, file_name: &str) -> Result<()> {
        valid_file_name(file_name)?;
        let dir = owned_dir(dir_name)?;
        let path = dir.join(file_name);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                    return Err(bad("refusing to remove non-regular test file"));
                }
                fs::remove_file(&path)?;
                Ok(())
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    pub(crate) fn profile_removed(root: &Path) -> Result<()> {
        if fs::symlink_metadata(root).is_ok() {
            return Err(bad("test profile directory still exists"));
        }
        let prefix = format!("nodekeep-test-{}-", std::process::id());
        let mut count = 0usize;
        for entry in fs::read_dir("/private/tmp")? {
            let entry = entry?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|s| s.starts_with(&prefix))
            {
                count += 1;
            }
        }
        if count != 0 {
            return Err(bad("leftover test profile directory exists"));
        }
        Ok(())
    }
}

#[cfg(test)]
impl Browser {
    pub(crate) fn set_settings_download_dir(&mut self, name: &str) -> Result<()> {
        let dir = crate::cdp::settings_test_fs::owned_dir(name)?;
        let path = dir.to_str().ok_or_else(|| bad("settings download path"))?;
        self.send(
            None,
            "Browser.setDownloadBehavior",
            json!({ "behavior": "allow", "downloadPath": path, "eventsEnabled": true }),
        )?;
        Ok(())
    }

    pub(crate) fn settings_download_event_summary(&self) -> Vec<String> {
        let Ok(feed) = self.feed.lock() else {
            return vec!["feed-lock-poisoned".into()];
        };
        let mut out = Vec::new();
        for event in feed.events.iter() {
            let method = event["method"].as_str().unwrap_or("");
            if !matches!(
                method,
                "Browser.downloadWillBegin"
                    | "Browser.downloadProgress"
                    | "Page.downloadWillBegin"
                    | "Page.downloadProgress"
            ) {
                continue;
            }
            let params = &event["params"];
            let mut fields: Vec<String> = Vec::new();
            for (key, label) in [
                ("guid", "guid"),
                ("suggestedFilename", "file"),
                ("state", "state"),
                ("receivedBytes", "received"),
                ("totalBytes", "total"),
            ] {
                let Some(value) = params.get(key) else { continue };
                if let Some(text) = value.as_str() {
                    fields.push(format!("{label}={text}"));
                } else if let Some(number) = value.as_i64() {
                    fields.push(format!("{label}={number}"));
                } else if let Some(number) = value.as_u64() {
                    fields.push(format!("{label}={number}"));
                }
            }
            if fields.is_empty() {
                out.push(method.to_owned());
            } else {
                out.push(format!("{method}({})", fields.join(",")));
            }
        }
        out
    }

    pub(crate) fn clear_settings_download_dir(&mut self) -> Result<()> {
        self.send(
            None,
            "Browser.setDownloadBehavior",
            json!({ "behavior": "deny" }),
        )?;
        Ok(())
    }

    pub(crate) fn set_settings_file_input(&mut self, p: &Page, file_name: &str) -> Result<()> {
        let path = crate::cdp::settings_test_fs::owned_file(
            crate::cdp::settings_test_fs::FIXTURES_DIR,
            file_name,
        )?;
        let node = self.node(p, "#settings-file")?;
        if node == 0 {
            return Err(bad("missing #settings-file input"));
        }
        let path = path.to_str().ok_or_else(|| bad("settings file path"))?;
        self.send(
            Some(p),
            "DOM.setFileInputFiles",
            json!({ "files": [path], "nodeId": node }),
        )?;
        Ok(())
    }
}
