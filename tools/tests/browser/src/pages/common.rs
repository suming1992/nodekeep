//! Shared fixtures for the daily browser pages (connections and proxies).

use crate::{bad, json, mock, wait_for, wire, Browser, Page, Response, Result, Server, Site, Value};
use prost::Message;
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::Duration,
};

pub(crate) const SYNTHETIC_SECRET: &str = "synthetic-test";

pub(crate) struct StatusPusher {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl StatusPusher {
    pub(crate) fn start(state: Arc<Mutex<mock::State>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = thread::spawn(move || loop {
            for _ in 0..20 {
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            let Ok(mut state) = state.lock() else { return };
            state.broadcast("SubscribeStatus");
        });
        Self { stop, thread: Some(handle) }
    }
}

impl Drop for StatusPusher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ExpectedCall {
    Select { group: &'static str, outbound: &'static str, status: u16 },
    UrlTest { outbound: &'static str, status: u16 },
    Close { id: &'static str, status: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CallKey {
    Select(String, String, u16),
    UrlTest(String, u16),
    Close(String, u16),
    Other(String),
}

impl ExpectedCall {
    fn key(&self) -> CallKey {
        match self {
            Self::Select { group, outbound, status } => {
                CallKey::Select((*group).into(), (*outbound).into(), *status)
            }
            Self::UrlTest { outbound, status } => CallKey::UrlTest((*outbound).into(), *status),
            Self::Close { id, status } => CallKey::Close((*id).into(), *status),
        }
    }
}

pub(crate) enum ExpectedDisconnects {
    None,
    Single(String, u16),
    Two(Vec<&'static str>),
    All,
    Calls { calls: Vec<ExpectedCall>, browser: bool },
}

impl Default for ExpectedDisconnects {
    fn default() -> Self { Self::None }
}

#[derive(Default)]
pub(crate) struct Expected {
    pub(crate) methods: &'static [&'static str],
    pub(crate) documents: usize,
    pub(crate) disconnects: ExpectedDisconnects,
}

pub(crate) fn check(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(bad(&message.into())) }
}

pub(crate) const STREAM_METHODS: [&str; 5] = [
    "SubscribeGroups", "SubscribeOutbounds", "SubscribeStatus", "SubscribeConnections", "SubscribeLog",
];

pub(crate) fn transient_node_error(e: &io::Error) -> bool {
    let message = e.to_string();
    message.contains("Could not find node")
        || message.contains("No node with given id")
        || message.contains("Invalid node")
        || message.contains("does not belong")
}

pub(crate) fn wait_cond(mut probe: impl FnMut() -> Result<(bool, String)>, what: &str) -> Result<()> {
    let mut last = String::from("<no observation>");
    let result = wait_for(Duration::from_secs(10), Duration::from_millis(50), || {
        let (ok, seen) = probe()?;
        last = seen;
        Ok(ok)
    });
    match result {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut && e.to_string().starts_with("wait elapsed ") => {
            Err(bad(&format!("timed out waiting for {what}; last seen: {last}; {e}")))
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn text_of(b: &mut Browser, p: &Page, selector: &str) -> Result<String> {
    b.text(p, selector)?
        .map(|s| s.trim().to_string())
        .ok_or_else(|| bad(&format!("missing text element {selector}")))
}

pub(crate) fn wait_text(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.text(p, selector) {
            Ok(actual) => {
                let shown = actual.as_deref().map(str::trim);
                Ok((shown == Some(expected), format!("{selector} text={shown:?}")))
            }
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} text {expected:?}"),
    )
}

pub(crate) fn wait_text_contains(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.text(p, selector) {
            Ok(actual) => {
                let shown = actual.as_deref().map(str::trim);
                Ok((shown.is_some_and(|s| s.contains(expected)), format!("{selector} text={shown:?}")))
            }
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} text containing {expected:?}"),
    )
}

pub(crate) fn wait_absent(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((true, format!("{selector} absent"))),
            Ok(_) => match b.text(p, selector) {
                Ok(Some(actual)) => {
                    Ok((false, format!("{selector} present, text={:?}", actual.trim())))
                }
                Ok(None) => Ok((false, format!("{selector} disappeared while reading text; rechecking"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading text: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} absent"),
    )
}

pub(crate) fn wait_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => match b.attr(p, selector, key) {
                Ok(actual) => {
                    Ok((actual.as_deref() == Some(expected), format!("{selector}[{key}]={actual:?}")))
                }
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading attribute: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} attribute {key}={expected:?}"),
    )
}

pub(crate) fn wait_present(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} present=false"))),
            Ok(_) => match b.text(p, selector) {
                Ok(Some(text)) => {
                    Ok((true, format!("{selector} present=true text={:?}", text.trim())))
                }
                Ok(None) => Ok((false, format!("{selector} disappeared while reading text; rechecking"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading text: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} present"),
    )
}

pub(crate) fn check_text(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    let actual = text_of(b, p, selector)?;
    check(actual == expected, format!("{selector} expected text {expected:?}, got {actual:?}"))
}

pub(crate) fn check_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    let actual = b.attr(p, selector, key)?;
    check(actual.as_deref() == Some(expected), format!("{selector} expected {key}={expected:?}, got {actual:?}"))
}

pub(crate) fn wait_selector(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => Ok((true, format!("{selector} present"))),
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} present"),
    )
}

pub(crate) fn wait_first_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => match b.attr(p, selector, key) {
                Ok(actual) => Ok((actual.as_deref() == Some(expected), format!("{selector}[{key}]={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading {key}: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} {key}={expected:?}"),
    )
}

pub(crate) fn verify_restricted_n(b: &mut Browser, p: &Page, documents: usize) -> Result<()> {
    wait_cond(
        || {
            let count = b.events(p).iter().filter(|e| {
                e["method"] == "Runtime.consoleAPICalled"
                    && e["params"]["args"][0]["value"] == "nk-http"
            }).count();
            Ok((count >= documents, format!("nk-http document reports={count}, need {documents}")))
        },
        &format!("{documents} restricted document report(s)"),
    )?;
    b.verify_restricted(p, documents)
        .map_err(|e| bad(&format!("restricted document verification failed: {e}")))
}

pub(crate) fn no_external_requests(events: &[Value]) -> Result<()> {
    let allowed = |url: &str| {
        if let Some(rest) = url.strip_prefix("http://127.0.0.1:")
            .or_else(|| url.strip_prefix("ws://127.0.0.1:"))
        {
            let port = rest.split(['/', '?', '#']).next().unwrap_or_default();
            port.len() == 5 && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| (48100..=48199).contains(&p))
        } else {
            url.starts_with("data:") || url.starts_with("blob:") || url.starts_with("about:")
        }
    };
    for event in events {
        for key in ["request", "url"] {
            let url = if key == "request" {
                event["params"]["request"]["url"].as_str()
            } else {
                event["params"]["url"].as_str()
            };
            if let Some(url) = url {
                if !allowed(url) {
                    return Err(bad(&format!(
                        "non-loopback request {:?} from event {}",
                        url, event["method"]
                    )));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn connection(
    id: &str,
    domain: &str,
    rule: &str,
    source: &str,
    destination: &str,
    upload: i64,
    download: i64,
    chain: &[&str],
) -> wire::ConnectionRow {
    wire::ConnectionRow {
        id: id.into(),
        inbound: "mixed-in".into(),
        inbound_type: "mixed".into(),
        ip_version: 4,
        network: "tcp".into(),
        source: source.into(),
        destination: destination.into(),
        domain: domain.into(),
        protocol: "tls".into(),
        from_outbound: chain.first().copied().unwrap_or("Proxy").into(),
        created_at: 1760000000,
        uplink_total: upload,
        downlink_total: download,
        rule: rule.into(),
        outbound: chain.last().copied().unwrap_or("Node-A").into(),
        outbound_type: "shadowsocks".into(),
        chain_list: chain.iter().map(|s| (*s).to_string()).collect(),
        process_info: Some(wire::ProcessInfo {
            process_id: 1234,
            process_path: "/usr/bin/curl".into(),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(crate) fn stored_map(b: &mut Browser, p: &Page, origin: &str) -> Result<BTreeMap<String, String>> {
    let outer = b.storage(p, origin)?;
    let raw = outer
        .get("nodekeep-rust-b/settings-v2")
        .ok_or_else(|| bad("missing settings-v2 storage"))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid settings-v2: {e}")))
}

pub(crate) fn stored_json(b: &mut Browser, p: &Page, origin: &str, key: &str) -> Result<Value> {
    let map = stored_map(b, p, origin)?;
    let raw = map.get(key).ok_or_else(|| bad(&format!("missing stored key {key}")))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid JSON at {key}: {e}")))
}

pub(crate) fn wait_stored_raw(b: &mut Browser, p: &Page, origin: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || {
            let map = stored_map(b, p, origin)?;
            let actual = map.get(key).cloned();
            Ok((actual.as_deref() == Some(expected), format!("{key}={actual:?}")))
        },
        &format!("stored {key} == {expected:?}"),
    )
}

pub(crate) fn wait_stored_json(b: &mut Browser, p: &Page, origin: &str, key: &str, expected: &Value) -> Result<()> {
    wait_cond(
        || {
            let map = stored_map(b, p, origin)?;
            let raw = map.get(key);
            let actual = raw.and_then(|s| serde_json::from_str::<Value>(s).ok());
            Ok((actual.as_ref() == Some(expected), format!("{key}={raw:?}")))
        },
        &format!("stored {key} == {expected}"),
    )
}

pub(crate) fn state_poisoned() -> io::Error {
    bad("mock state poisoned")
}

pub(crate) fn push_connection(mock: &mock::Mock, row: wire::ConnectionRow) -> Result<()> {
    let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
    state.events(
        wire::ConnectionEvents {
            events: vec![wire::ConnectionEvent {
                kind: 0,
                id: row.id.clone(),
                connection: Some(row),
                ..Default::default()
            }],
            reset: false,
        },
        true,
    );
    Ok(())
}

pub(crate) fn update_connection(mock: &mock::Mock, id: &str, up: i64, down: i64) -> Result<()> {
    let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
    state.events(
        wire::ConnectionEvents {
            events: vec![wire::ConnectionEvent {
                kind: 1,
                id: id.into(),
                uplink_delta: up,
                downlink_delta: down,
                ..Default::default()
            }],
            reset: false,
        },
        true,
    );
    Ok(())
}

pub(crate) fn wait_disconnects(mock: &mock::Mock, total: usize, forbid_all: bool, what: &str) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let disconnect: Vec<_> = state.requests.iter()
                .filter(|r| matches!(r.method.as_str(), "CloseConnection" | "CloseAllConnections"))
                .collect();
            let done = disconnect.iter().filter(|r| r.status.is_some()).count();
            let all = disconnect.iter().any(|r| {
                r.method == "CloseAllConnections" && r.status.is_some()
            });
            let seen: Vec<String> = disconnect.iter()
                .map(|r| format!("{}(status={:?},authorized={})", r.method, r.status, r.authorized))
                .collect();
            Ok((done >= total || (forbid_all && all), format!("disconnect requests={seen:?}")))
        },
        what,
    )
}

pub(crate) fn disconnect_records(mock: &mock::Mock) -> Result<Vec<(String, String, bool, Option<u16>)>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    let mut records = Vec::new();
    for r in &state.requests {
        if r.method == "CloseConnection" {
            let req = wire::CloseConnectionRequest::decode(r.payload.as_slice())
                .map_err(|e| bad(&format!("cannot decode CloseConnection payload: {e}")))?;
            records.push((r.method.clone(), req.id, r.authorized, r.status));
        } else if r.method == "CloseAllConnections" {
            records.push((r.method.clone(), String::new(), r.authorized, r.status));
        }
    }
    Ok(records)
}

pub(crate) fn check_single_close(records: &[(String, String, bool, Option<u16>)], id: &str, status: u16) -> Result<()> {
    check(records.len() == 1, format!("expected exactly 1 disconnect request, got {records:?}"))?;
    let (method, actual, authorized, code) = &records[0];
    check(
        method == "CloseConnection" && actual == id && *authorized && *code == Some(status),
        format!("expected CloseConnection({id}) authorized status {status}, got {records:?}"),
    )
}

pub(crate) fn check_two_closes(records: &[(String, String, bool, Option<u16>)], ids: &[&str]) -> Result<()> {
    check(records.len() == ids.len(), format!("expected {} disconnect requests, got {records:?}", ids.len()))?;
    let mut actual = Vec::new();
    for (method, id, authorized, code) in records {
        check(
            method == "CloseConnection" && *authorized && *code == Some(0),
            format!("expected authorized CloseConnection status 0, got {records:?}"),
        )?;
        actual.push(id.as_str());
    }
    actual.sort_unstable();
    let mut want = ids.to_vec();
    want.sort_unstable();
    check(actual == want, format!("expected CloseConnection ids {want:?}, got {actual:?}"))
}

pub(crate) fn wait_streams(mock: &mock::Mock) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let active: Vec<(&str, usize)> = STREAM_METHODS.iter()
                .map(|m| (*m, state.active(m)))
                .collect();
            Ok((active.iter().all(|(_, n)| *n >= 1), format!("active subscriptions={active:?}")))
        },
        "five mock subscriptions",
    )
}

pub(crate) fn wait_new_streams(mock: &mock::Mock) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let active: Vec<(&str, usize)> = STREAM_METHODS.iter()
                .map(|m| (*m, state.active(m)))
                .collect();
            let missing: Vec<&str> = STREAM_METHODS.iter().copied()
                .filter(|m| state.active(m) < 1 || !state.requests.iter()
                    .any(|r| r.method == *m && r.status.is_some()))
                .collect();
            Ok((missing.is_empty(), format!("active={active:?}, new subscription records missing={missing:?}")))
        },
        "five new subscriptions from reloaded document",
    )
}

pub(crate) fn clear_requests(mock: &mock::Mock) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.requests.clear();
    Ok(())
}

pub(crate) fn await_reload(b: &mut Browser, p: &Page, mock: &mock::Mock, documents: usize) -> Result<()> {
    // Confirm the new document first, then online and subscriptions, then clear history.
    verify_restricted_n(b, p, documents)?;
    b.wait(p, "#app[data-running]:not([hidden])")?;
    b.wait(p, "#connection-status[data-phase=online]")?;
    wait_new_streams(mock)?;
    wait_attr(b, p, "html", "data-offline", "unavailable")?;
    clear_requests(mock)
}

pub(crate) fn check_close_all(records: &[(String, String, bool, Option<u16>)]) -> Result<()> {
    check(records.len() == 1, format!("expected exactly 1 CloseAllConnections request, got {records:?}"))?;
    let (method, id, authorized, status) = &records[0];
    check(
        method == "CloseAllConnections" && id.is_empty() && *authorized && *status == Some(0),
        format!("expected authorized CloseAllConnections status 0, got {records:?}"),
    )
}

pub(crate) fn recheck_single_close(mock: &mock::Mock, id: &str, status: u16) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_single_close(&records, id, status)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

pub(crate) fn recheck_two_closes(mock: &mock::Mock, ids: &[&str]) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_two_closes(&records, ids)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

pub(crate) fn recheck_close_all(mock: &mock::Mock) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_close_all(&records)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

fn observe_calls(mock: &mock::Mock) -> Result<Vec<CallKey>> {
    let records: Vec<(String, bool, bool, Vec<u8>, Option<u16>)> = {
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        state.requests.iter().map(|r| {
            (r.method.clone(), r.websocket, r.authorized, r.payload.clone(), r.status)
        }).collect()
    };
    let mut out = Vec::new();
    for (method, websocket, authorized, payload, status) in records {
        if !authorized {
            return Err(bad(&format!("mock request {method} was not authorized")));
        }
        let Some(status) = status else {
            return Err(bad(&format!("mock request {method} has no final status (still in flight?)")));
        };
        if websocket {
            return Err(bad(&format!("unexpected websocket request {method}")));
        }
        match method.as_str() {
            "SelectOutbound" => {
                let req = wire::SelectOutbound::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode SelectOutbound payload: {e}")))?;
                out.push(CallKey::Select(req.group, req.outbound, status));
            }
            "URLTest" => {
                let req = wire::UrlTest::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode URLTest payload: {e}")))?;
                out.push(CallKey::UrlTest(req.outbound, status));
            }
            "CloseConnection" => {
                let req = wire::CloseConnectionRequest::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode CloseConnection payload: {e}")))?;
                out.push(CallKey::Close(req.id, status));
            }
            other => out.push(CallKey::Other(format!("{other}(status={status})"))),
        }
    }
    Ok(out)
}

pub(crate) fn check_calls(mock: &mock::Mock, expected: &[ExpectedCall]) -> Result<Vec<String>> {
    let mut want: Vec<CallKey> = expected.iter().map(ExpectedCall::key).collect();
    want.sort();
    let mut got = observe_calls(mock)?;
    got.sort();
    check(
        got == want,
        format!("complete request list mismatch: expected {want:?}, observed {got:?}"),
    )?;
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    Ok(state.requests.iter().map(|r| r.method.clone()).collect())
}

fn service_methods(events: &[Value]) -> Vec<String> {
    events.iter().filter(|e| e["method"] == "Network.requestWillBeSent").filter_map(|e| {
        let request = &e["params"]["request"];
        if request["method"].as_str() != Some("POST") {
            return None;
        }
        let url = request["url"].as_str()?;
        let (_, tail) = url.split_once("/daemon.StartedService/")?;
        let method = tail.split(['?', '#']).next()?;
        (!method.is_empty()).then(|| method.to_string())
    }).collect()
}

fn is_write_method(method: &str) -> bool {
    matches!(method, "SelectOutbound" | "URLTest" | "CloseConnection" | "CloseAllConnections")
}

fn write_methods(methods: &[String]) -> Vec<String> {
    methods.iter().filter(|m| is_write_method(m)).cloned().collect()
}

fn sorted(mut methods: Vec<String>) -> Vec<String> {
    methods.sort();
    methods
}

pub(crate) fn wait_browser_methods(b: &Browser, p: &Page, mark: usize, expected: &[String]) -> Result<()> {
    let want = sorted(expected.to_vec());
    let mut last = Vec::new();
    let matched = wait_for(Duration::from_secs(2), Duration::from_millis(20), || {
        let events = b.events(p);
        let slice = events.get(mark..).unwrap_or(&[]);
        last = sorted(service_methods(slice));
        Ok(last == want)
    }).is_ok();
    if matched {
        Ok(())
    } else {
        Err(bad(&format!(
            "browser request events differ from mock request list: browser={last:?}, mock={want:?}"
        )))
    }
}

pub(crate) fn check_writes_both_sides(b: &Browser, p: &Page, mock: &mock::Mock, what: &str) -> Result<()> {
    let mock_methods = {
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        state.requests.iter().map(|r| r.method.clone()).collect::<Vec<_>>()
    };
    let mock_writes = sorted(write_methods(&mock_methods));
    let mut seen = sorted(write_methods(&service_methods(&b.events(p))));
    let matched = wait_for(Duration::from_secs(2), Duration::from_millis(20), || {
        seen = sorted(write_methods(&service_methods(&b.events(p))));
        Ok(seen == mock_writes)
    }).is_ok();
    check(
        matched,
        format!("{what}: browser write requests {seen:?} differ from mock requests {mock_writes:?}"),
    )?;
    let browser_disconnects: Vec<&String> = seen.iter()
        .filter(|m| matches!(m.as_str(), "CloseConnection" | "CloseAllConnections"))
        .collect();
    let mock_disconnects: Vec<&String> = mock_writes.iter()
        .filter(|m| matches!(m.as_str(), "CloseConnection" | "CloseAllConnections"))
        .collect();
    check(
        browser_disconnects.is_empty() && mock_disconnects.is_empty(),
        format!("{what}: unexpected disconnect requests: browser={browser_disconnects:?}, mock={mock_disconnects:?}"),
    )?;
    Ok(())
}

pub(crate) fn wait_notice(
    b: &mut Browser,
    p: &Page,
    key: &str,
    parts: &[&str],
    class: &str,
) -> Result<()> {
    let selector = format!("#ui-messages [data-key='{key}']");
    wait_cond(
        || match b.text(p, &selector) {
            Ok(Some(actual)) => match b.attr(p, &selector, "class") {
                Ok(Some(shown)) => {
                    let ok = shown == class && parts.iter().all(|part| actual.contains(part));
                    Ok((ok, format!("notice {key} class={shown:?} text={actual:?}")))
                }
                Ok(None) => Ok((false, format!("notice {key} class missing, text={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("notice {key} node changed while reading class: {e}")))
                }
                Err(e) => Err(e),
            },
            Ok(None) => Ok((false, format!("notice {key} absent"))),
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("notice {key} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("notice {key} class {class} containing {parts:?}"),
    )
}

pub(crate) fn wait_notices_clear(b: &mut Browser, p: &Page) -> Result<()> {
    wait_absent(b, p, "#ui-messages > div")
}

pub(crate) fn wait_no_blockers(
    b: &mut Browser,
    p: &Page,
    allowed_dialog: Option<&str>,
    allow_menu: bool,
) -> Result<()> {
    wait_notices_clear(b, p)?;
    if allow_menu {
        wait_present(b, p, "#ui-menu")?;
    } else {
        wait_absent(b, p, "#ui-menu")?;
    }
    match allowed_dialog {
        Some(selector) => {
            wait_present(b, p, &format!("{selector}[open]"))?;
            wait_absent(b, p, &format!("dialog[open]:not({selector})"))?;
        }
        None => wait_absent(b, p, "dialog[open]")?,
    }
    Ok(())
}

pub(crate) fn click_clear(
    b: &mut Browser,
    p: &Page,
    selector: &str,
    allowed_dialog: Option<&str>,
    allow_menu: bool,
) -> Result<()> {
    wait_no_blockers(b, p, allowed_dialog, allow_menu)?;
    b.wait(p, selector)?;
    b.click_selector(p, selector)
}

fn run_case_with(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    route: &str,
    reduced_motion: bool,
    extra_settings: &[(&str, &str)],
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    let dropped_start = b.dropped_events();
    let mock = mock::Mock::mounted(state, None, "/edge")?;
    let pusher = StatusPusher::start(mock.state.clone());
    let files = site.clone();
    let host = Server::serve(None, move |request| {
        if request.path == "/seed" {
            Response::new(200, "text/html", "<title>Seed</title>")
        } else {
            files.file(&request.path, false)
        }
    })?;
    let origin = host.url();
    let p = b.restricted_page()?;
    if reduced_motion {
        b.stable_display(&p)?;
    }
    if let Some((w, h, mobile)) = viewport {
        b.viewport(&p, w, h, mobile, 1)?;
    }
    let result = (|| -> Result<Expected> {
        b.goto(&p, &format!("{origin}/seed"))?;
        b.wait(&p, "title")?;
        let prefs = json!({
            "language": "English",
            "theme": "Light",
            "backends": [{
                "id": "synthetic-backend",
                "endpoint": format!("http://127.0.0.1:{}/edge", mock.server.port),
                "label": "Synthetic",
                "password": SYNTHETIC_SECRET,
            }],
            "active_id": "synthetic-backend",
            "imported": true,
            "backends_imported": true,
        });
        let mut stored = BTreeMap::new();
        stored.insert("nodekeep-rust-b/preferences-v1", prefs.to_string());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-ip-check".into(), "false".into());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-connection-check".into(), "false".into());
        for (key, value) in extra_settings {
            stored.insert((*key).into(), (*value).into());
        }
        let raw = serde_json::to_string(&stored)?;
        b.store(&p, &origin, "nodekeep-rust-b/settings-v2", &raw)?;
        b.goto(&p, &format!("{origin}/{route}"))?;
        b.wait(&p, "#app[data-running]:not([hidden])")?;
        b.wait(&p, "#connection-status[data-phase=online]")?;
        wait_streams(&mock)?;
        verify_restricted_n(b, &p, 2)?;
        wait_attr(b, &p, "html", "data-offline", "unavailable")?;
        let release = b.attr(&p, "html", "data-release")?.unwrap_or_default();
        check(
            release == site.release()?,
            format!("displayed release {release:?} does not match package {:?}", site.release()?),
        )?;
        clear_requests(&mock)?;
        let event_mark = b.events(&p).len();
        let expected = scenario(b, &p, &mock, &origin)?;
        wait_attr(b, &p, "#connection-status", "data-phase", "online")?;
        let recovery = b.node(&p, "#recovery[data-failure]:not([hidden])")?;
        check(recovery == 0, format!("recovery screen is visible: node={recovery}"))?;
        verify_restricted_n(b, &p, expected.documents)?;
        let events = b.events(&p);
        check(events.len() < 4096, format!("page event buffer too full: {}", events.len()))?;
        no_external_requests(&events)?;
        {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let extra: Vec<&str> = state.requests.iter()
                .filter(|r| !expected.methods.contains(&r.method.as_str()))
                .map(|r| r.method.as_str())
                .collect();
            check(
                extra.is_empty(),
                format!("unexpected backend requests (probe or reconnect): {extra:?}"),
            )?;
        }
        match &expected.disconnects {
            ExpectedDisconnects::None => {}
            ExpectedDisconnects::Single(id, status) => recheck_single_close(&mock, id, *status)?,
            ExpectedDisconnects::Two(ids) => recheck_two_closes(&mock, ids)?,
            ExpectedDisconnects::All => recheck_close_all(&mock)?,
            ExpectedDisconnects::Calls { calls, browser } => {
                let mock_methods = check_calls(&mock, calls)?;
                if *browser {
                    wait_browser_methods(&*b, &p, event_mark, &mock_methods)?;
                }
            }
        }
        let dropped = b.dropped_events().saturating_sub(dropped_start);
        check(dropped == 0, format!("dropped CDP events in this scenario: {dropped}"))?;
        println!(
            "case-ready origin={origin} release={} events={}",
            site.release()?, events.len()
        );
        Ok(expected)
    })();
    let close_result = b.close_page(p);
    drop(pusher);
    drop(host);
    drop(mock);
    result?;
    close_result?;
    Ok(())
}

pub(crate) fn run_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    run_case_with(b, site, state, viewport, "#/connections", false, &[], scenario)
}

pub(crate) fn run_proxy_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    extra_settings: &[(&str, &str)],
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    run_case_with(b, site, state, viewport, "#/proxies", true, extra_settings, scenario)
}
